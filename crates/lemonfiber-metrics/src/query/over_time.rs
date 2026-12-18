//! Functions over a range: each series' samples within the range before a step folded
//! into the step's value.

use promql_parser::parser::Expr;

use super::eval::{failed, merged, Evaluator};
use super::functions::absent_labels;
use super::quantile::quantile;
use super::select::loaded;
use super::value::{counted as float_count, kahan_inc, nameless, seconds, Series};
use super::{eval, subquery, Refused};
use crate::day::Point;

/// A range argument's series and where each step reads them.
struct Ranged {
    series: Vec<Series>,
    offset: i64,
    at: Option<i64>,
    range: i64,
}

fn ranged(evaluator: &Evaluator<'_, '_>, expr: &Expr) -> Result<Ranged, Refused> {
    match expr {
        Expr::MatrixSelector(matrix) => {
            let run = evaluator.run;
            Ok(Ranged {
                series: loaded(evaluator, &matrix.vs)?.as_ref().clone(),
                offset: eval::offset_ms(matrix.vs.offset.as_ref()),
                at: eval::at_ms(matrix.vs.at.as_ref(), run.query_start, run.query_end),
                range: eval::millis(matrix.range),
            })
        }
        Expr::Subquery(inner) => {
            let answered = subquery::answered(evaluator, inner)?;
            Ok(Ranged {
                series: answered.series,
                offset: answered.offset,
                at: answered.at,
                range: answered.range,
            })
        }
        _ => Err(failed("expected a range")),
    }
}

/// What the range function `name` answers at every step.
pub(crate) fn evaluate(
    evaluator: &Evaluator<'_, '_>,
    name: &str,
    args: &[&Expr],
) -> Result<Vec<Series>, Refused> {
    let fold = folding(name)
        .ok_or_else(|| Refused::bad_data(format!("function {name:?} is not evaluated")))?;
    let index = args
        .iter()
        .position(|arg| matches!(arg, Expr::MatrixSelector(_) | Expr::Subquery(_)))
        .unwrap_or(0);
    let mut scalars = Vec::new();
    for (at, arg) in args.iter().enumerate() {
        if at != index {
            let values = evaluator
                .series(arg)?
                .into_iter()
                .next()
                .map(|series| series.points)
                .unwrap_or_default();
            scalars.push(values);
        }
    }
    let Some(argument) = args.get(index) else {
        return Ok(Vec::new());
    };
    let mut range = ranged(evaluator, argument)?;
    let keeps_name = matches!(name, "last_over_time" | "first_over_time");
    let mut out = Vec::new();
    for stored in &mut range.series {
        stored.points.retain(|point| !point.is_stale());
        let (mut first, mut last) = (0, 0);
        let mut points = Vec::new();
        for (step, at) in evaluator.steps().enumerate() {
            evaluator.in_time()?;
            let end = range.at.unwrap_or(at) - range.offset;
            let start = end - range.range;
            first = slid(&stored.points, first, start);
            last = slid(&stored.points, last, end);
            let window = stored.points.get(first..last).unwrap_or_default();
            if window.is_empty() {
                continue;
            }
            let parameter = scalars
                .first()
                .and_then(|values| values.get(step))
                .map_or(f64::NAN, |point| point.value);
            let reading = Reading {
                points: window,
                start,
                end,
                step_at: at,
                range: range.range,
                parameter,
            };
            if let Some(value) = fold(&reading) {
                points.push(Point { at_ms: at, value });
            }
        }
        if !points.is_empty() {
            evaluator.hold(points.len())?;
            let labels = if keeps_name {
                std::mem::take(&mut stored.labels)
            } else {
                nameless(std::mem::take(&mut stored.labels))
            };
            out.push(Series { labels, points });
        }
    }
    if name == "absent_over_time" {
        return absent_over_time(evaluator, &out, argument);
    }
    merged(out)
}

/// The index of the first point of `points` taken after `to`, searched on from `from`.
fn slid(points: &[Point], from: usize, to: i64) -> usize {
    let mut index = from;
    while points.get(index).is_some_and(|point| point.at_ms <= to) {
        index += 1;
    }
    index
}

fn absent_over_time(
    evaluator: &Evaluator<'_, '_>,
    answered: &[Series],
    arg: &Expr,
) -> Result<Vec<Series>, Refused> {
    let steps = evaluator.step_count();
    if answered.iter().any(|series| series.points.len() == steps) {
        return Ok(Vec::new());
    }
    let found: std::collections::HashSet<i64> = answered
        .iter()
        .flat_map(|series| series.points.iter().map(|point| point.at_ms))
        .collect();
    if answered.len() > 1 && found.len() == steps {
        return Ok(Vec::new());
    }
    let mut points = Vec::new();
    for at in evaluator.steps() {
        evaluator.in_time()?;
        if !found.contains(&at) {
            evaluator.hold(1)?;
            points.push(Point {
                at_ms: at,
                value: 1.0,
            });
        }
    }
    Ok(vec![Series {
        labels: absent_labels(arg),
        points,
    }])
}

/// One series' samples within the range before one step.
struct Reading<'p> {
    points: &'p [Point],
    start: i64,
    end: i64,
    step_at: i64,
    range: i64,
    parameter: f64,
}

type Fold = fn(&Reading<'_>) -> Option<f64>;

fn folding(name: &str) -> Option<Fold> {
    Some(match name {
        "rate" => |r| extrapolated(r, true, true),
        "increase" => |r| extrapolated(r, true, false),
        "delta" => |r| extrapolated(r, false, false),
        "irate" => |r| instant_change(r, true),
        "idelta" => |r| instant_change(r, false),
        "avg_over_time" => |r| Some(average(r.points)),
        "sum_over_time" => |r| Some(sum(r.points)),
        "count_over_time" => |r| Some(float_count(r.points.len())),
        "min_over_time" => |r| {
            Some(extreme(r.points, |current, kept| {
                current < kept || kept.is_nan()
            }))
        },
        "max_over_time" => |r| {
            Some(extreme(r.points, |current, kept| {
                current > kept || kept.is_nan()
            }))
        },
        "last_over_time" => |r| r.points.last().map(|point| point.value),
        "first_over_time" => |r| r.points.first().map(|point| point.value),
        "present_over_time" | "absent_over_time" => |_| Some(1.0),
        "stdvar_over_time" => |r| Some(variance(r.points)),
        "stddev_over_time" => |r| Some(variance(r.points).sqrt()),
        "quantile_over_time" => |r| {
            let mut values: Vec<f64> = r.points.iter().map(|point| point.value).collect();
            Some(quantile(r.parameter, &mut values))
        },
        "changes" => |r| {
            Some(counted(r.points, |previous, current| {
                current.partial_cmp(&previous) != Some(std::cmp::Ordering::Equal)
                    && !(current.is_nan() && previous.is_nan())
            }))
        },
        "resets" => |r| Some(counted(r.points, |previous, current| current < previous)),
        "deriv" => |r| match r.points {
            [first, _, ..] => Some(regression(r.points, first.at_ms).0),
            _ => None,
        },
        "predict_linear" => |r| {
            (r.points.len() >= 2).then(|| {
                let (slope, intercept) = regression(r.points, r.step_at);
                slope * r.parameter + intercept
            })
        },
        _ => return None,
    })
}

fn extrapolated(reading: &Reading<'_>, counter: bool, rate: bool) -> Option<f64> {
    let points = reading.points;
    let [first, .., last] = points else {
        return None;
    };
    let mut result = last.value - first.value;
    if counter {
        result = points
            .windows(2)
            .filter_map(|pair| match pair {
                [previous, current] if current.value < previous.value => Some(previous.value),
                _ => None,
            })
            .fold(result, |sum, value| sum + value);
    }
    let mut to_start = seconds(first.at_ms - reading.start);
    let mut to_end = seconds(reading.end - last.at_ms);
    let sampled = seconds(last.at_ms - first.at_ms);
    let average = sampled / float_count(points.len() - 1);
    let threshold = average * 1.1;
    if to_start >= threshold {
        to_start = average / 2.0;
    }
    if counter {
        let mut to_zero = to_start;
        if result > 0.0 && first.value >= 0.0 {
            to_zero = sampled * (first.value / result);
        }
        if to_zero < to_start {
            to_start = to_zero;
        }
    }
    if to_end >= threshold {
        to_end = average / 2.0;
    }
    let mut factor = 1.0;
    if sampled != 0.0 {
        factor = (sampled + to_start + to_end) / sampled;
    }
    if rate {
        factor /= seconds(reading.range);
    }
    Some(result * factor)
}

fn instant_change(reading: &Reading<'_>, rate: bool) -> Option<f64> {
    let [.., previous, last] = reading.points else {
        return None;
    };
    let interval = last.at_ms - previous.at_ms;
    if interval == 0 {
        return None;
    }
    let mut result = last.value;
    if !rate || last.value.partial_cmp(&previous.value) != Some(std::cmp::Ordering::Less) {
        result = last.value - previous.value;
    }
    if rate {
        result /= seconds(interval);
    }
    Some(result)
}

fn average(points: &[Point]) -> f64 {
    let (mut sum, mut count) = (points.first().map_or(f64::NAN, |point| point.value), 1.0);
    let (mut mean, mut compensation, mut incremental) = (0.0, 0.0, false);
    for (index, point) in points.iter().enumerate().skip(1) {
        count = float_count(index + 1);
        if !incremental {
            let (next, next_compensation) = kahan_inc(point.value, sum, compensation);
            if !next.is_infinite() {
                (sum, compensation) = (next, next_compensation);
                continue;
            }
            incremental = true;
            mean = sum / (count - 1.0);
            compensation /= count - 1.0;
        }
        let q = (count - 1.0) / count;
        (mean, compensation) = kahan_inc(point.value / count, q * mean, q * compensation);
    }
    if incremental {
        mean + compensation
    } else {
        sum / count + compensation / count
    }
}

fn sum(points: &[Point]) -> f64 {
    let (mut sum, mut compensation) = (0.0, 0.0);
    for point in points {
        (sum, compensation) = kahan_inc(point.value, sum, compensation);
    }
    if sum.is_infinite() {
        sum
    } else {
        sum + compensation
    }
}

fn extreme(points: &[Point], replaces: fn(f64, f64) -> bool) -> f64 {
    let mut kept = points.first().map_or(f64::NAN, |point| point.value);
    for point in points {
        if replaces(point.value, kept) {
            kept = point.value;
        }
    }
    kept
}

fn variance(points: &[Point]) -> f64 {
    let (mut count, mut mean, mut mean_compensation, mut aux, mut aux_compensation) =
        (0.0, 0.0, 0.0, 0.0, 0.0);
    for point in points {
        count += 1.0;
        let delta = point.value - (mean + mean_compensation);
        (mean, mean_compensation) = kahan_inc(delta / count, mean, mean_compensation);
        (aux, aux_compensation) = kahan_inc(
            delta * (point.value - (mean + mean_compensation)),
            aux,
            aux_compensation,
        );
    }
    (aux + aux_compensation) / count
}

fn counted(points: &[Point], counts: fn(f64, f64) -> bool) -> f64 {
    float_count(
        points
            .windows(2)
            .filter(
                |pair| matches!(pair, [previous, current] if counts(previous.value, current.value)),
            )
            .count(),
    )
}

/// The least-squares line through `points`, its slope a second and its value at `origin`.
#[expect(
    clippy::float_cmp,
    reason = "a run of exactly one value is a flat line, as Prometheus reads it"
)]
fn regression(points: &[Point], origin: i64) -> (f64, f64) {
    let mut count = 0.0;
    let (mut times, mut times_carry) = (0.0, 0.0);
    let (mut values, mut values_carry) = (0.0, 0.0);
    let (mut products, mut products_carry) = (0.0, 0.0);
    let (mut squares, mut squares_carry) = (0.0, 0.0);
    let first = points.first().map_or(f64::NAN, |point| point.value);
    let flat = points.iter().all(|point| point.value == first);
    for point in points {
        count += 1.0;
        let time = seconds(point.at_ms - origin);
        (times, times_carry) = kahan_inc(time, times, times_carry);
        (values, values_carry) = kahan_inc(point.value, values, values_carry);
        (products, products_carry) = kahan_inc(time * point.value, products, products_carry);
        (squares, squares_carry) = kahan_inc(time * time, squares, squares_carry);
    }
    if flat {
        if first.is_infinite() {
            return (f64::NAN, f64::NAN);
        }
        return (0.0, first);
    }
    let (times, values) = (times + times_carry, values + values_carry);
    let (products, squares) = (products + products_carry, squares + squares_carry);
    let together = products - times * values / count;
    let spread = squares - times * times / count;
    let slope = together / spread;
    (slope, values / count - slope * times / count)
}
