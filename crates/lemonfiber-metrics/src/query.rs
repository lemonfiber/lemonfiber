//! `PromQL` over the stored series: a query read by `promql-parser`, refused where it asks
//! for what the store does not hold or what Prometheus evaluates only behind a feature
//! flag, and otherwise evaluated as Prometheus' engine evaluates it.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use promql_parser::parser::value::ValueType;
use promql_parser::parser::{Expr, VectorSelector};

use crate::day::Point;
use crate::labels::Labels;

mod aggregate;
mod binary;
mod calendar;
mod eval;
mod functions;
mod over_time;
mod quantile;
mod reach;
mod select;
pub mod served;
mod subquery;
#[cfg(test)]
mod tests;
mod value;

/// A sample's value as Prometheus writes it: the shortest decimal that reads back as it,
/// `NaN`, `+Inf` or `-Inf`.
#[must_use]
pub fn formatted(value: f64) -> String {
    value::go_format(value)
}

/// The most samples one query holds at once.
pub const MOST_SAMPLES: usize = 5_000_000;

/// How long one query may run.
pub const MOST_TIME: Duration = Duration::from_secs(120);

/// The most steps a range query answers per series.
pub const MOST_STEPS: i64 = 11_000;

/// The stored series a query reads.
pub trait Source {
    /// Every series `wanted` takes, with its points from `from_ms` to `to_ms` inclusive in
    /// time order, stale markers among them; `None` where they hold more than `most` points.
    fn select(
        &self,
        from_ms: i64,
        to_ms: i64,
        wanted: &dyn Fn(&Labels) -> bool,
        most: usize,
    ) -> Option<Vec<Stored>>;

    /// The labels of every series `wanted` takes that holds a point from `from_ms` to
    /// `to_ms` inclusive, each once.
    fn labelled(
        &self,
        from_ms: i64,
        to_ms: i64,
        wanted: &dyn Fn(&Labels) -> bool,
    ) -> BTreeSet<Labels>;
}

/// A stored series and its points.
#[derive(Debug, Clone, PartialEq)]
pub struct Stored {
    /// The series' labels, its name among them.
    pub labels: Labels,
    /// Its samples in time order.
    pub points: Vec<Point>,
}

/// Why a query was refused, as Prometheus' HTTP API types it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// The query or its parameters cannot be read, or ask for what is not evaluated.
    BadData,
    /// The query failed while it was evaluated.
    Execution,
    /// The query ran past its time.
    Timeout,
}

impl Fault {
    /// The name Prometheus' HTTP API gives this fault.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::BadData => "bad_data",
            Self::Execution => "execution",
            Self::Timeout => "timeout",
        }
    }
}

/// A query refused, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// Which kind of refusal it is.
    pub fault: Fault,
    /// What was refused, in Prometheus' words where Prometheus has them.
    pub message: String,
}

impl Refused {
    pub(crate) fn bad_data(message: impl Into<String>) -> Self {
        Self {
            fault: Fault::BadData,
            message: message.into(),
        }
    }

    fn query(message: impl std::fmt::Display) -> Self {
        Self::bad_data(format!("invalid parameter \"query\": {message}"))
    }
}

/// One series' value at one instant.
#[derive(Debug, Clone, PartialEq)]
pub struct Sampled {
    /// The series' labels.
    pub labels: Labels,
    /// The instant, in milliseconds since the epoch.
    pub at_ms: i64,
    /// The value.
    pub value: f64,
}

/// What a query answers, shaped as Prometheus' result types.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// A single number.
    Scalar(Sampled),
    /// A single string at an instant.
    Text {
        /// The instant, in milliseconds since the epoch.
        at_ms: i64,
        /// The string.
        value: String,
    },
    /// Each series' value at one instant.
    Vector(Vec<Sampled>),
    /// Each series' values over a run of instants.
    Matrix(Vec<Stored>),
}

impl Answer {
    /// The name Prometheus' HTTP API gives this answer's type.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Scalar(_) => "scalar",
            Self::Text { .. } => "string",
            Self::Vector(_) => "vector",
            Self::Matrix(_) => "matrix",
        }
    }
}

/// A query read and checked, ready to be evaluated.
#[derive(Debug, Clone)]
pub struct Query {
    expr: Expr,
}

/// What the store does not evaluate, by function or aggregation name.
static NOT_EVALUATED: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    let mut reasons = HashMap::new();
    for name in [
        "histogram_avg",
        "histogram_count",
        "histogram_sum",
        "histogram_fraction",
        "histogram_stddev",
        "histogram_stdvar",
    ] {
        reasons.insert(
            name,
            "it reads native histograms, which the store does not hold",
        );
    }
    for name in [
        "end",
        "double_exponential_smoothing",
        "histogram_quantiles",
        "info",
        "integral",
        "max_of",
        "min_of",
        "range",
        "sort_by_label",
        "sort_by_label_desc",
        "start",
        "step",
        "mad_over_time",
        "ts_of_min_over_time",
        "ts_of_max_over_time",
        "ts_of_last_over_time",
        "ts_of_first_over_time",
        "limitk",
        "limit_ratio",
    ] {
        reasons.insert(
            name,
            "Prometheus evaluates it only with promql-experimental-functions",
        );
    }
    reasons
});

impl Query {
    /// `text` read as `PromQL`.
    ///
    /// # Errors
    ///
    /// `bad_data` where `text` is not `PromQL`, or asks for what the store does not evaluate.
    pub fn parse(text: &str) -> Result<Self, Refused> {
        read(text).map(|expr| Self { expr }).map_err(Refused::query)
    }

    /// What the query answers at `at_ms`.
    ///
    /// # Errors
    ///
    /// `execution` where evaluating it fails, `timeout` where it runs past [`MOST_TIME`].
    pub fn instant(&self, source: &dyn Source, at_ms: i64) -> Result<Answer, Refused> {
        let answered = self.evaluated(source, at_ms, at_ms, 1)?;
        let value = |series: &[value::Series]| {
            series
                .first()
                .and_then(|first| first.points.first())
                .map_or(f64::NAN, |point| point.value)
        };
        let series = match answered {
            value::Value::Text(value) => return Ok(Answer::Text { at_ms, value }),
            value::Value::Series(series) => series,
        };
        Ok(match self.expr.value_type() {
            ValueType::Scalar => Answer::Scalar(Sampled {
                labels: Labels::new(),
                at_ms,
                value: value(&series),
            }),
            ValueType::Matrix => Answer::Matrix(matrix(value::Value::Series(series))),
            _ => Answer::Vector(
                series
                    .into_iter()
                    .filter_map(|each| {
                        each.points.first().map(|point| Sampled {
                            labels: each.labels,
                            at_ms,
                            value: point.value,
                        })
                    })
                    .collect(),
            ),
        })
    }

    /// What the query answers at each step from `start_ms` to `end_ms`, its series in label
    /// order.
    ///
    /// # Errors
    ///
    /// `bad_data` where the steps cannot be answered or the query answers neither a scalar
    /// nor an instant vector, `execution` where evaluating it fails, `timeout` where it runs
    /// past [`MOST_TIME`].
    pub fn range(
        &self,
        source: &dyn Source,
        start_ms: i64,
        end_ms: i64,
        step_ms: i64,
    ) -> Result<Answer, Refused> {
        stepped(start_ms, end_ms, step_ms)?;
        let kind = self.expr.value_type();
        if !matches!(kind, ValueType::Scalar | ValueType::Vector) {
            let named = if kind == ValueType::Matrix {
                "range vector"
            } else {
                "string"
            };
            return Err(Refused::query(format!(
                "invalid expression type \"{named}\" for range query, must be Scalar or instant Vector"
            )));
        }
        let mut series = matrix(self.evaluated(source, start_ms, end_ms, step_ms)?);
        series.sort_by(|a, b| a.labels.cmp(&b.labels));
        Ok(Answer::Matrix(series))
    }

    fn evaluated(
        &self,
        source: &dyn Source,
        start: i64,
        end: i64,
        interval: i64,
    ) -> Result<value::Value, Refused> {
        let run = eval::Run {
            source,
            windows: reach::windows(&self.expr, start, end),
            loaded: RefCell::new(HashMap::new()),
            deadline: Instant::now() + MOST_TIME,
            most_samples: MOST_SAMPLES,
            samples: Cell::new(0),
            query_start: start,
            query_end: end,
        };
        let evaluator = eval::Evaluator {
            run: &run,
            start,
            end,
            interval,
        };
        evaluator.eval(&self.expr)
    }
}

/// The refusal of a range that ends before it starts.
fn ordered(start_ms: i64, end_ms: i64) -> Result<(), Refused> {
    if end_ms < start_ms {
        return Err(Refused::bad_data(
            "invalid parameter \"end\": end timestamp must not be before start time",
        ));
    }
    Ok(())
}

/// The refusal of a range whose steps cannot be answered: one that ends before it starts,
/// steps of no width, or more steps than [`MOST_STEPS`].
fn stepped(start_ms: i64, end_ms: i64, step_ms: i64) -> Result<(), Refused> {
    ordered(start_ms, end_ms)?;
    if step_ms <= 0 {
        return Err(Refused::bad_data(
            "invalid parameter \"step\": zero or negative query resolution step widths are not accepted. Try a positive integer",
        ));
    }
    resolved(start_ms, end_ms, step_ms)
}

/// The refusal of more steps than [`MOST_STEPS`] from `start_ms` to `end_ms`.
pub(crate) fn resolved(start_ms: i64, end_ms: i64, step_ms: i64) -> Result<(), Refused> {
    if end_ms.saturating_sub(start_ms) / step_ms > MOST_STEPS {
        return Err(Refused::bad_data(
            "exceeded maximum resolution of 11,000 points per timeseries. Try decreasing the query resolution (?step=XX)",
        ));
    }
    Ok(())
}

/// The series `value` holds as stored series; none where it is a string.
fn matrix(value: value::Value) -> Vec<Stored> {
    let value::Value::Series(series) = value else {
        return Vec::new();
    };
    series
        .into_iter()
        .map(|each| Stored {
            labels: each.labels,
            points: each.points,
        })
        .collect()
}

/// `text` read as `PromQL`, or why not: what does not parse, or asks for what is not
/// evaluated.
fn read(text: &str) -> Result<Expr, String> {
    let expr = promql_parser::parser::parse(text).map_err(|error| unread(text).unwrap_or(error))?;
    refusal(&expr).map_or(Ok(expr), Err)
}

/// `text` read as a series selector, as Prometheus reads `match[]`, or why not.
pub(crate) fn selector(text: &str) -> Result<VectorSelector, String> {
    match read(text)? {
        Expr::VectorSelector(selector) if selector.offset.is_none() && selector.at.is_none() => {
            Ok(selector)
        }
        _ => Err(format!(
            "{} is not a series selector",
            binary::go_quote(text)
        )),
    }
}

/// What a query that did not parse asks for that `promql-parser` does not read, named.
fn unread(text: &str) -> Option<String> {
    let literals =
        regex::Regex::new(r#""(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|`[^`]*`|#[^\n]*"#).ok()?;
    let text = literals.replace_all(text, |found: &regex::Captures<'_>| {
        if found
            .get(0)
            .is_some_and(|found| found.as_str().starts_with('#'))
        {
            ""
        } else {
            "\"\""
        }
    });
    let duration =
        regex::Regex::new(r"(?i)\[[^\]]*[-+*/%^()][^\]]*\]|\boffset\s*[-+]?\s*[\w(]*\(").ok()?;
    if duration.is_match(&text) {
        return Some("duration expressions are not evaluated".to_owned());
    }
    let called = regex::Regex::new(r"([A-Za-z_][A-Za-z0-9_]*)\s*\(").ok()?;
    if let Some((name, reason)) = called.captures_iter(&text).find_map(|found| {
        let name = found.get(1)?.as_str();
        NOT_EVALUATED.get(name).map(|reason| (name, reason))
    }) {
        return Some(format!("{name} is not evaluated: {reason}"));
    }
    let modifier = regex::Regex::new(r"[\w\]})]\s+(anchored|smoothed)\b").ok()?;
    if let Some(found) = modifier.captures(&text).and_then(|found| found.get(1)) {
        return Some(format!("the {} modifier is not evaluated", found.as_str()));
    }
    let bitwise = regex::Regex::new(r"[\w\]})]\s+(bitand|bitor|bitxor)\b").ok()?;
    if let Some(found) = bitwise.captures(&text).and_then(|found| found.get(1)) {
        return Some(format!("the {} operator is not evaluated", found.as_str()));
    }
    let trim = regex::Regex::new(r"[<>]/").ok()?;
    if let Some(found) = trim.find(&text) {
        return Some(format!(
            "the {} operator is not evaluated: it reads native histograms, which the store does not hold",
            found.as_str()
        ));
    }
    let unquoted = regex::Regex::new(r"[^\x00-\x7f]|(?:^|[^\w.])[A-Za-z_:][\w:]*\.").ok()?;
    unquoted.is_match(&text).then(|| {
        "a name with a dot or a letter outside ASCII is read only quoted, as {\"http.requests\"}"
            .to_owned()
    })
}

/// Why `expr` is refused, where it asks for what is not evaluated.
fn refusal(expr: &Expr) -> Option<String> {
    let name = match expr {
        Expr::Call(call) => Some(call.func.name.to_owned()),
        Expr::Aggregate(aggregate) => Some(aggregate.op.to_string()),
        _ => None,
    };
    if let Some((name, reason)) = name.and_then(|name| {
        NOT_EVALUATED
            .get(name.as_str())
            .map(|reason| (name, reason))
    }) {
        return Some(format!("{name} is not evaluated: {reason}"));
    }
    match expr {
        Expr::VectorSelector(selector) if !selector.matchers.or_matchers.is_empty() => {
            Some("\"or\" between label matchers is not PromQL".to_owned())
        }
        Expr::MatrixSelector(matrix) if !matrix.vs.matchers.or_matchers.is_empty() => {
            Some("\"or\" between label matchers is not PromQL".to_owned())
        }
        Expr::Binary(binary)
            if binary.modifier.as_ref().is_some_and(|modifier| {
                modifier.fill_values.lhs.is_some() || modifier.fill_values.rhs.is_some()
            }) =>
        {
            Some("fill modifiers are not evaluated: Prometheus evaluates them only with promql-binop-fill-modifiers".to_owned())
        }
        Expr::Binary(binary) => refusal(&binary.lhs).or_else(|| refusal(&binary.rhs)),
        Expr::Aggregate(aggregate) => {
            refusal(&aggregate.expr).or_else(|| aggregate.param.as_deref().and_then(refusal))
        }
        Expr::Call(call) => call.args.args.iter().find_map(|arg| refusal(arg)),
        Expr::Unary(unary) => refusal(&unary.expr),
        Expr::Paren(paren) => refusal(&paren.expr),
        Expr::Subquery(subquery) => refusal(&subquery.expr),
        Expr::Extension(_) => Some("extension expressions are not evaluated".to_owned()),
        _ => None,
    }
}
