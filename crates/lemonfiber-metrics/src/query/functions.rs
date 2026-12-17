//! Function calls: those over an instant vector or scalars, answered step by step, and
//! the dispatch to those over a range.

use std::collections::HashMap;

use promql_parser::parser::value::ValueType;
use promql_parser::parser::{Call, Expr};

use super::binary::{scalar_of as scalar, side};
use super::eval::{constant, failed, merged, Evaluator};
use super::quantile::{bucket_quantile, Bucket};
use super::value::{float, go_int64, is_metadata, nameless, Sample, Series, Value};
use super::{calendar, Refused};
use crate::labels::Labels;

/// The label a classic histogram's bucket bound is held under.
const BUCKET: &str = "le";

/// What `call` answers at every step.
pub(crate) fn evaluate(evaluator: &Evaluator<'_, '_>, call: &Call) -> Result<Value, Refused> {
    let name = call.func.name;
    let args: Vec<&Expr> = call.args.args.iter().map(|arg| unwrapped(arg)).collect();
    if let (true, Some(Expr::VectorSelector(selector))) = (name == "timestamp", args.first()) {
        let series = super::select::instant_points(evaluator, selector, true)?;
        return merged(
            series
                .into_iter()
                .map(|each| Series {
                    labels: nameless(each.labels),
                    points: each.points,
                })
                .collect(),
        )
        .map(Value::Series);
    }
    if name == "start_timestamp" {
        return Ok(Value::Series(Vec::new()));
    }
    if args
        .iter()
        .any(|arg| matches!(arg, Expr::MatrixSelector(_) | Expr::Subquery(_)))
    {
        return super::over_time::evaluate(evaluator, name, &args).map(Value::Series);
    }
    match name {
        "label_replace" => return label_replace(evaluator, &args).map(Value::Series),
        "label_join" => return label_join(evaluator, &args).map(Value::Series),
        _ => {}
    }
    let inputs = args
        .iter()
        .map(|arg| {
            if arg.value_type() == ValueType::String {
                Ok(Vec::new())
            } else {
                evaluator.series(arg)
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let answer = per_step(name, &args)?;
    evaluator
        .each_step(&inputs, |at, vectors| Ok(answer(at, vectors)))
        .map(Value::Series)
}

/// `expr` with the parentheses around it taken off.
fn unwrapped(mut expr: &Expr) -> &Expr {
    while let Expr::Paren(paren) = expr {
        expr = &paren.expr;
    }
    expr
}

type Answer<'f> = Box<dyn Fn(i64, &[Vec<Sample>]) -> Vec<Sample> + 'f>;

/// Each float sample of the first argument mapped through `f`, its name taken off.
fn mapped(f: impl Fn(f64) -> f64 + 'static) -> Answer<'static> {
    Box::new(move |_, vectors| {
        side(vectors, 0)
            .iter()
            .map(|sample| Sample {
                labels: nameless(sample.labels.clone()),
                at_ms: sample.at_ms,
                value: f(sample.value),
            })
            .collect()
    })
}

fn unary(name: &str) -> Option<fn(f64) -> f64> {
    Some(match name {
        "abs" => f64::abs,
        "ceil" => f64::ceil,
        "floor" => f64::floor,
        "exp" => f64::exp,
        "sqrt" => f64::sqrt,
        "ln" => f64::ln,
        "log2" => f64::log2,
        "log10" => f64::log10,
        "sin" => f64::sin,
        "cos" => f64::cos,
        "tan" => f64::tan,
        "asin" => f64::asin,
        "acos" => f64::acos,
        "atan" => f64::atan,
        "sinh" => f64::sinh,
        "cosh" => f64::cosh,
        "tanh" => f64::tanh,
        "asinh" => f64::asinh,
        "acosh" => f64::acosh,
        "atanh" => f64::atanh,
        "rad" => |v| v * (std::f64::consts::PI / 180.0),
        "deg" => |v| v * (180.0 / std::f64::consts::PI),
        "sgn" => |v| {
            if v < 0.0 {
                -1.0
            } else if v > 0.0 {
                1.0
            } else {
                v
            }
        },
        _ => return None,
    })
}

fn per_step<'f>(name: &'f str, args: &'f [&'f Expr]) -> Result<Answer<'f>, Refused> {
    if let Some(f) = unary(name) {
        return Ok(mapped(f));
    }
    if let Some(f) = calendar::part(name) {
        return Ok(Box::new(move |at, vectors| calendar::dated(f, at, vectors)));
    }
    Ok(match name {
        "round" => Box::new(|at, vectors| {
            let nearest = if vectors.len() > 1 {
                scalar(vectors, 1)
            } else {
                1.0
            };
            let inverse = 1.0 / nearest;
            mapped(move |v| (v * inverse + 0.5).floor() / inverse)(at, vectors)
        }),
        "clamp" => {
            Box::new(|_, vectors| clamped(side(vectors, 0), scalar(vectors, 1), scalar(vectors, 2)))
        }
        "clamp_min" => {
            Box::new(|_, vectors| clamped(side(vectors, 0), scalar(vectors, 1), f64::INFINITY))
        }
        "clamp_max" => {
            Box::new(|_, vectors| clamped(side(vectors, 0), f64::NEG_INFINITY, scalar(vectors, 1)))
        }
        "scalar" => Box::new(|_, vectors| {
            let value = match side(vectors, 0) {
                [only] => only.value,
                _ => f64::NAN,
            };
            vec![constant(value)]
        }),
        "vector" => Box::new(|_, vectors| vec![constant(scalar(vectors, 0))]),
        "time" => Box::new(|at, _| vec![constant(float(at) / 1000.0)]),
        "pi" => Box::new(|_, _| vec![constant(std::f64::consts::PI)]),
        "timestamp" => mapped_at(),
        "sort" => Box::new(|_, vectors| sorted(side(vectors, 0), false)),
        "sort_desc" => Box::new(|_, vectors| sorted(side(vectors, 0), true)),
        "absent" => {
            let labels = args
                .first()
                .map_or_else(Labels::new, |arg| absent_labels(arg));
            Box::new(move |_, vectors| {
                if side(vectors, 0).is_empty() {
                    vec![Sample {
                        labels: labels.clone(),
                        at_ms: 0,
                        value: 1.0,
                    }]
                } else {
                    Vec::new()
                }
            })
        }
        "histogram_quantile" => {
            Box::new(|_, vectors| histogram_quantile(scalar(vectors, 0), side(vectors, 1)))
        }
        other => {
            return Err(Refused::bad_data(format!(
                "function {other:?} is not evaluated"
            )))
        }
    })
}

fn mapped_at() -> Answer<'static> {
    Box::new(|_, vectors| {
        side(vectors, 0)
            .iter()
            .map(|sample| Sample {
                labels: nameless(sample.labels.clone()),
                at_ms: sample.at_ms,
                value: float(sample.at_ms) / 1000.0,
            })
            .collect()
    })
}

fn clamped(vector: &[Sample], least: f64, most: f64) -> Vec<Sample> {
    if most < least {
        return Vec::new();
    }
    vector
        .iter()
        .map(|sample| Sample {
            labels: nameless(sample.labels.clone()),
            at_ms: sample.at_ms,
            value: super::value::go_max(least, super::value::go_min(most, sample.value)),
        })
        .collect()
}

/// `vector` in ascending order, or descending, NaN last either way.
fn sorted(vector: &[Sample], descending: bool) -> Vec<Sample> {
    let mut out = vector.to_vec();
    out.sort_by(|a, b| match (a.value.is_nan(), b.value.is_nan()) {
        (true, true) => std::cmp::Ordering::Equal,
        (true, false) => std::cmp::Ordering::Greater,
        (false, true) => std::cmp::Ordering::Less,
        (false, false) if descending => b
            .value
            .partial_cmp(&a.value)
            .unwrap_or(std::cmp::Ordering::Equal),
        (false, false) => a
            .value
            .partial_cmp(&b.value)
            .unwrap_or(std::cmp::Ordering::Equal),
    });
    out
}

/// The labels `absent` answers for `expr`: those a selector sets with a single equality.
pub(crate) fn absent_labels(expr: &Expr) -> Labels {
    let selector = match expr {
        Expr::VectorSelector(selector) => selector,
        Expr::MatrixSelector(matrix) => &matrix.vs,
        _ => return Labels::new(),
    };
    let mut labels = Labels::new();
    let mut set: HashMap<&str, bool> = HashMap::new();
    for matcher in &selector.matchers.matchers {
        if is_metadata(&matcher.name) {
            continue;
        }
        let equal = matches!(matcher.op, promql_parser::label::MatchOp::Equal);
        if equal && !set.get(matcher.name.as_str()).copied().unwrap_or(false) {
            labels.insert(matcher.name.clone(), matcher.value.clone());
            set.insert(&matcher.name, true);
        } else {
            labels.remove(&matcher.name);
        }
    }
    labels
}

fn histogram_quantile(q: f64, vector: &[Sample]) -> Vec<Sample> {
    let mut order: Vec<Labels> = Vec::new();
    let mut histograms: HashMap<Labels, Vec<Bucket>> = HashMap::new();
    for sample in vector {
        let Some(upper) = sample
            .labels
            .get(BUCKET)
            .and_then(|text| text.parse::<f64>().ok())
            .filter(|upper| !upper.is_nan())
        else {
            continue;
        };
        let mut key = sample.labels.clone();
        key.remove(BUCKET);
        histograms
            .entry(key.clone())
            .or_insert_with(|| {
                order.push(key);
                Vec::new()
            })
            .push(Bucket {
                upper,
                count: sample.value,
            });
    }
    order
        .into_iter()
        .filter_map(|key| {
            let mut buckets = histograms.remove(&key)?;
            Some(Sample {
                labels: nameless(key),
                at_ms: 0,
                value: bucket_quantile(q, &mut buckets),
            })
        })
        .collect()
}

/// The regular expression `label_replace` matches with, anchored at both ends.
fn anchored(pattern: &str) -> Result<regex::Regex, Refused> {
    regex::Regex::new(&format!("^(?s:{pattern})$")).map_err(|_| {
        failed(format!(
            "invalid regular expression in label_replace(): {pattern}"
        ))
    })
}

fn text(expr: &Expr) -> &str {
    match expr {
        Expr::StringLiteral(text) => &text.val,
        _ => "",
    }
}

fn argument<'e>(args: &[&'e Expr], index: usize) -> &'e str {
    args.get(index).map_or("", |arg| text(arg))
}

fn first_series(evaluator: &Evaluator<'_, '_>, args: &[&Expr]) -> Result<Vec<Series>, Refused> {
    args.first()
        .map_or_else(|| Ok(Vec::new()), |arg| evaluator.series(arg))
}

fn label_replace(evaluator: &Evaluator<'_, '_>, args: &[&Expr]) -> Result<Vec<Series>, Refused> {
    let (destination, replacement, source) =
        (argument(args, 1), argument(args, 2), argument(args, 3));
    let pattern = anchored(argument(args, 4))?;
    if destination.is_empty() {
        return Err(failed(format!(
            "invalid destination label name in label_replace(): {destination}"
        )));
    }
    let mut series = first_series(evaluator, args)?;
    for each in &mut series {
        let value = each
            .labels
            .get(source)
            .map_or("", String::as_str)
            .to_owned();
        if let Some(captures) = pattern.captures(&value) {
            let mut replaced = String::new();
            captures.expand(replacement, &mut replaced);
            if replaced.is_empty() {
                each.labels.remove(destination);
            } else {
                each.labels.insert(destination.to_owned(), replaced);
            }
        }
    }
    merged(series)
}

fn label_join(evaluator: &Evaluator<'_, '_>, args: &[&Expr]) -> Result<Vec<Series>, Refused> {
    let (destination, separator) = (argument(args, 1), argument(args, 2));
    let sources: Vec<&str> = args.iter().skip(3).map(|arg| text(arg)).collect();
    if let Some(empty) = sources.iter().find(|source| source.is_empty()) {
        return Err(failed(format!(
            "invalid source label name in label_join(): {empty}"
        )));
    }
    if destination.is_empty() {
        return Err(failed(format!(
            "invalid destination label name in label_join(): {destination}"
        )));
    }
    let mut series = first_series(evaluator, args)?;
    for each in &mut series {
        let joined = sources
            .iter()
            .map(|source| each.labels.get(*source).map_or("", String::as_str))
            .collect::<Vec<_>>()
            .join(separator);
        if joined.is_empty() {
            each.labels.remove(destination);
        } else {
            each.labels.insert(destination.to_owned(), joined);
        }
    }
    merged(series)
}

/// Seconds since the epoch as Go reads a sample's value for the date functions: rounded
/// down to a whole second.
pub(crate) fn whole_seconds(value: f64) -> i64 {
    go_int64(value.floor())
}
