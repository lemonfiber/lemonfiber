//! An expression evaluated over a run of steps, each node answering every step at once
//! as Prometheus' engine does.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use promql_parser::parser::{AtModifier, Expr, Offset, VectorSelector};

use super::value::{nameless, Sample, Series, Value};
use super::{Fault, Refused, Source};
use crate::day::Point;
use crate::labels::Labels;

/// How far back an instant selector looks for a series' latest sample.
pub(crate) const LOOKBACK_MS: i64 = 5 * 60 * 1000;

/// The step of a subquery that names none: Prometheus' default evaluation interval.
pub(crate) const SUBQUERY_STEP_MS: i64 = 60 * 1000;

/// What one query run shares between its evaluators: the store, the series each selector
/// loaded, and the bounds the run is held to.
pub(crate) struct Run<'a> {
    pub source: &'a dyn Source,
    pub windows: HashMap<usize, (i64, i64)>,
    pub loaded: RefCell<HashMap<usize, Rc<Vec<Series>>>>,
    pub deadline: Instant,
    pub most_samples: usize,
    pub samples: Cell<usize>,
    pub query_start: i64,
    pub query_end: i64,
}

/// One evaluation: the run it belongs to and the steps it answers.
pub(crate) struct Evaluator<'r, 'a> {
    pub run: &'r Run<'a>,
    pub start: i64,
    pub end: i64,
    pub interval: i64,
}

/// A refusal Prometheus' engine answers as an execution error.
pub(crate) fn failed(message: impl Into<String>) -> Refused {
    Refused {
        fault: Fault::Execution,
        message: message.into(),
    }
}

/// The refusal for two series of one answer that end up with the same labels.
pub(crate) fn same_labelset() -> Refused {
    failed("vector cannot contain metrics with the same labelset")
}

/// A duration in whole milliseconds.
pub(crate) fn millis(duration: Duration) -> i64 {
    i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
}

/// An offset in milliseconds, earlier for a positive one.
pub(crate) fn offset_ms(offset: Option<&Offset>) -> i64 {
    match offset {
        None => 0,
        Some(Offset::Pos(duration)) => millis(*duration),
        Some(Offset::Neg(duration)) => -millis(*duration),
    }
}

/// The instant an `@` modifier pins an expression to.
pub(crate) fn at_ms(at: Option<&AtModifier>, query_start: i64, query_end: i64) -> Option<i64> {
    at.map(|at| match at {
        AtModifier::Start => query_start,
        AtModifier::End => query_end,
        AtModifier::At(time) => match time.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(after) => millis(after),
            Err(before) => -millis(before.duration()),
        },
    })
}

impl<'r, 'a> Evaluator<'r, 'a> {
    /// An evaluator of the same run over other steps.
    pub(crate) const fn over(&self, start: i64, end: i64, interval: i64) -> Evaluator<'r, 'a> {
        Evaluator {
            run: self.run,
            start,
            end,
            interval,
        }
    }

    /// Every step this evaluation answers.
    pub(crate) fn steps(&self) -> impl Iterator<Item = i64> + use<> {
        let (start, end, interval) = (self.start, self.end, self.interval);
        std::iter::successors(Some(start), move |at| at.checked_add(interval))
            .take_while(move |at| *at <= end)
    }

    /// How many steps this evaluation answers.
    pub(crate) fn step_count(&self) -> usize {
        self.end
            .checked_sub(self.start)
            .filter(|span| *span >= 0)
            .and_then(|span| span.checked_div(self.interval))
            .and_then(|steps| usize::try_from(steps).ok())
            .map_or(0, |steps| steps.saturating_add(1))
    }

    /// Whether this evaluation answers a single step.
    pub(crate) const fn is_instant(&self) -> bool {
        self.start == self.end
    }

    /// A refusal once the run is past its deadline.
    pub(crate) fn in_time(&self) -> Result<(), Refused> {
        if Instant::now() > self.run.deadline {
            return Err(Refused {
                fault: Fault::Timeout,
                message: "query timed out in expression evaluation".to_owned(),
            });
        }
        Ok(())
    }

    /// `count` more samples held, refused past the run's bound.
    pub(crate) fn hold(&self, count: usize) -> Result<(), Refused> {
        let held = self.run.samples.get().saturating_add(count);
        self.run.samples.set(held);
        if held > self.run.most_samples {
            return Err(failed(
                "query processing would load too many samples into memory in query execution",
            ));
        }
        Ok(())
    }

    /// What `expr` answers at every step.
    pub(crate) fn eval(&self, expr: &Expr) -> Result<Value, Refused> {
        self.in_time()?;
        match expr {
            Expr::Aggregate(aggregate) => super::aggregate::evaluate(self, aggregate),
            Expr::Unary(unary) => self.negated(&unary.expr),
            Expr::Binary(binary) => super::binary::evaluate(self, binary),
            Expr::Paren(paren) => self.eval(&paren.expr),
            Expr::Subquery(subquery) => super::subquery::evaluate(self, subquery),
            Expr::NumberLiteral(number) => {
                let value = number.val;
                self.each_step(&[], |_, _| Ok(vec![constant(value)]))
                    .map(Value::Series)
            }
            Expr::StringLiteral(text) => Ok(Value::Text(text.val.clone())),
            Expr::VectorSelector(selector) => {
                super::select::instant(self, selector).map(Value::Series)
            }
            Expr::MatrixSelector(matrix) => super::select::ranged(self, matrix).map(Value::Series),
            Expr::Call(call) => super::functions::evaluate(self, call),
            Expr::Extension(_) => Err(Refused::bad_data("extension expressions are not evaluated")),
        }
    }

    /// What `expr` answers as series, refused where it answers a string.
    pub(crate) fn series(&self, expr: &Expr) -> Result<Vec<Series>, Refused> {
        match self.eval(expr)? {
            Value::Series(series) => Ok(series),
            Value::Text(_) => Err(failed("expected a series, got a string")),
        }
    }

    fn negated(&self, expr: &Expr) -> Result<Value, Refused> {
        let mut series = self.series(expr)?;
        for each in &mut series {
            each.labels = nameless(std::mem::take(&mut each.labels));
            for point in &mut each.points {
                point.value = -point.value;
            }
        }
        merged(series).map(Value::Series)
    }

    /// Series answered step by step: `answer` takes each input's samples at a step and
    /// gives the step's output, which is gathered into series.
    pub(crate) fn each_step(
        &self,
        inputs: &[Vec<Series>],
        mut answer: impl FnMut(i64, &[Vec<Sample>]) -> Result<Vec<Sample>, Refused>,
    ) -> Result<Vec<Series>, Refused> {
        let mut cursors: Vec<Vec<usize>> = inputs.iter().map(|each| vec![0; each.len()]).collect();
        let mut gathered = Gathered::default();
        for at in self.steps() {
            self.in_time()?;
            let vectors: Vec<Vec<Sample>> = inputs
                .iter()
                .zip(&mut cursors)
                .map(|(series, cursors)| gather(series, cursors, at))
                .collect();
            let output = answer(at, &vectors)?;
            self.hold(output.len())?;
            gathered.add(at, output)?;
        }
        Ok(gathered.series)
    }
}

/// A sample with no labels: a number at a step.
pub(crate) fn constant(value: f64) -> Sample {
    Sample {
        labels: Labels::new(),
        at_ms: 0,
        value,
    }
}

/// The samples `series` hold at `at`, each series' cursor moved past it.
pub(crate) fn gather(series: &[Series], cursors: &mut [usize], at: i64) -> Vec<Sample> {
    let mut vector = Vec::new();
    for (each, cursor) in series.iter().zip(cursors.iter_mut()) {
        if let Some(point) = each.points.get(*cursor).filter(|point| point.at_ms == at) {
            *cursor += 1;
            vector.push(Sample {
                labels: each.labels.clone(),
                at_ms: at,
                value: point.value,
            });
        }
    }
    vector
}

/// Output samples gathered into series in the order each first appeared, two samples of one
/// labelset at one step refused.
#[derive(Default)]
pub(crate) struct Gathered {
    pub series: Vec<Series>,
    index: HashMap<Labels, usize>,
}

impl Gathered {
    /// The samples one step answered, added to their series.
    pub(crate) fn add(&mut self, at: i64, samples: Vec<Sample>) -> Result<(), Refused> {
        for sample in samples {
            let point = Point {
                at_ms: at,
                value: sample.value,
            };
            if let Some(series) = self
                .index
                .get(&sample.labels)
                .and_then(|&index| self.series.get_mut(index))
            {
                if series.points.last().is_some_and(|last| last.at_ms == at) {
                    return Err(same_labelset());
                }
                series.points.push(point);
            } else {
                self.index.insert(sample.labels.clone(), self.series.len());
                self.series.push(Series {
                    labels: sample.labels,
                    points: vec![point],
                });
            }
        }
        Ok(())
    }
}

/// Series that share a labelset merged into one, refused where two hold the same step.
pub(crate) fn merged(series: Vec<Series>) -> Result<Vec<Series>, Refused> {
    let mut index: HashMap<Labels, usize> = HashMap::new();
    let mut out: Vec<Series> = Vec::with_capacity(series.len());
    let mut doubled = false;
    for each in series {
        if let Some(kept) = index.get(&each.labels).and_then(|&at| out.get_mut(at)) {
            kept.points.extend(each.points);
            doubled = true;
        } else {
            index.insert(each.labels.clone(), out.len());
            out.push(each);
        }
    }
    if doubled {
        for each in &mut out {
            each.points.sort_by_key(|point| point.at_ms);
            if each
                .points
                .windows(2)
                .any(|pair| matches!(pair, [a, b] if a.at_ms == b.at_ms))
            {
                return Err(same_labelset());
            }
        }
    }
    Ok(out)
}

/// Whether `labels` are a series `selector` selects.
pub(crate) fn selects(selector: &VectorSelector, labels: &Labels) -> bool {
    let value = |name: &str| labels.get(name).map_or("", String::as_str);
    if selector
        .name
        .as_ref()
        .is_some_and(|name| value(crate::labels::NAME) != name)
    {
        return false;
    }
    selector
        .matchers
        .matchers
        .iter()
        .all(|matcher| matcher.is_match(value(&matcher.name)))
}
