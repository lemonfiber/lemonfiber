//! Stored series read for a selector: loaded once a run over the window the selector
//! reaches, then answered at each step from a sample within the lookback, or as the
//! samples within a range.

use std::rc::Rc;

use promql_parser::parser::{MatrixSelector, VectorSelector};

use super::eval::{at_ms, millis, offset_ms, selects, Evaluator, LOOKBACK_MS};
use super::value::Series;
use super::Refused;
use crate::day::Point;

/// The series `selector` selects, loaded on its first use in the run.
pub(crate) fn loaded(
    evaluator: &Evaluator<'_, '_>,
    selector: &VectorSelector,
) -> Result<Rc<Vec<Series>>, Refused> {
    let key = std::ptr::from_ref(selector) as usize;
    if let Some(series) = evaluator.run.loaded.borrow().get(&key) {
        return Ok(Rc::clone(series));
    }
    let run = evaluator.run;
    let (from, to) = run.windows.get(&key).copied().unwrap_or((0, -1));
    let most = run.most_samples.saturating_sub(run.samples.get());
    let wanted = |labels: &crate::labels::Labels| selects(selector, labels);
    let stored = run.source.select(from, to, &wanted, most).ok_or_else(|| {
        super::eval::failed(
            "query processing would load too many samples into memory in query execution",
        )
    })?;
    let points = stored.iter().map(|each| each.points.len()).sum();
    evaluator.hold(points)?;
    let series: Rc<Vec<Series>> = Rc::new(
        stored
            .into_iter()
            .map(|each| Series {
                labels: each.labels,
                points: each.points,
            })
            .collect(),
    );
    run.loaded.borrow_mut().insert(key, Rc::clone(&series));
    Ok(series)
}

/// Where `selector` reads at `step`: the instant its `@` pins it to, less its offset.
pub(crate) fn reference(
    evaluator: &Evaluator<'_, '_>,
    selector: &VectorSelector,
    step: i64,
) -> i64 {
    let run = evaluator.run;
    at_ms(selector.at.as_ref(), run.query_start, run.query_end).unwrap_or(step)
        - offset_ms(selector.offset.as_ref())
}

/// The latest sample of `points` at or before `reference` and within the lookback, unless
/// it marks the series stale.
pub(crate) fn latest(points: &[Point], reference: i64) -> Option<Point> {
    let after = points.partition_point(|point| point.at_ms <= reference);
    let point = *points.get(after.checked_sub(1)?)?;
    if point.at_ms <= reference - LOOKBACK_MS || point.is_stale() {
        return None;
    }
    Some(point)
}

/// The samples of `points` after `from` up to and including `to`, stale markers left out.
pub(crate) fn within(points: &[Point], from: i64, to: i64) -> Vec<Point> {
    let first = points.partition_point(|point| point.at_ms <= from);
    let last = points.partition_point(|point| point.at_ms <= to);
    points
        .get(first..last)
        .unwrap_or_default()
        .iter()
        .filter(|point| !point.is_stale())
        .copied()
        .collect()
}

/// What an instant selector answers at every step: each series' latest sample, kept with
/// the instant it was taken at when `sampled` asks for it, else with the step's value.
pub(crate) fn instant_points(
    evaluator: &Evaluator<'_, '_>,
    selector: &VectorSelector,
    sampled: bool,
) -> Result<Vec<Series>, Refused> {
    let stored = loaded(evaluator, selector)?;
    let mut answered = Vec::new();
    for each in stored.iter() {
        evaluator.in_time()?;
        let points: Vec<Point> = evaluator
            .steps()
            .filter_map(|step| {
                latest(&each.points, reference(evaluator, selector, step)).map(|point| Point {
                    at_ms: step,
                    value: if sampled {
                        super::value::seconds(point.at_ms)
                    } else {
                        point.value
                    },
                })
            })
            .collect();
        if !points.is_empty() {
            evaluator.hold(points.len())?;
            answered.push(Series {
                labels: each.labels.clone(),
                points,
            });
        }
    }
    Ok(answered)
}

/// What an instant selector answers at every step.
pub(crate) fn instant(
    evaluator: &Evaluator<'_, '_>,
    selector: &VectorSelector,
) -> Result<Vec<Series>, Refused> {
    instant_points(evaluator, selector, false)
}

/// What a range selector answers on its own, at a single step: each series' samples
/// within the range.
pub(crate) fn ranged(
    evaluator: &Evaluator<'_, '_>,
    matrix: &MatrixSelector,
) -> Result<Vec<Series>, Refused> {
    if !evaluator.is_instant() {
        return Err(super::eval::failed(
            "cannot do range evaluation of matrix selector",
        ));
    }
    let stored = loaded(evaluator, &matrix.vs)?;
    let to = reference(evaluator, &matrix.vs, evaluator.start);
    let from = to - millis(matrix.range);
    let mut answered = Vec::new();
    for each in stored.iter() {
        let points = within(&each.points, from, to);
        if !points.is_empty() {
            evaluator.hold(points.len())?;
            answered.push(Series {
                labels: each.labels.clone(),
                points,
            });
        }
    }
    Ok(answered)
}
