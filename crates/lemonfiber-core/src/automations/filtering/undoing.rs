//! A run of changes to the filters put back: judged on a copy of what is kept before any of
//! it is, and put back as one change of the record with its own entries in the journal.

use super::store::{self, Filters};
use super::{checking, entry};
use crate::app::putting_back::OPERATION as UNDOING;
use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::Instant;
use crate::journal::{Change, Kind};

/// What cannot be put back, and why.
type Refused = (String, String);

/// Why a change of `run`, oldest first, cannot be put back, with what it was made to; none
/// where every one can be, or the run changed no filter.
pub(crate) fn unfilterable(ctx: &Ctx, run: &[&Change]) -> Option<Refused> {
    let target = run
        .iter()
        .rev()
        .find(|change| matches!(change.kind, Kind::Filtered { .. }))?
        .target
        .clone();
    match store::kept(ctx) {
        Ok(mut filters) => undone(&mut filters, run, ctx.stamp()).err(),
        Err(problem) => Some((target, problem.summary)),
    }
}

/// Put back every change of `run`, oldest first, made to a filter, `at` that moment, all of
/// them or none.
///
/// # Errors
///
/// `refused` of what cannot be put back and why, where the filters are no longer as they were
/// judged; or where they cannot be held, read, written or journalled.
pub(crate) fn refiltered(
    ctx: &Ctx,
    run: &[&Change],
    at: Instant,
    refused: &dyn Fn(&str, &str) -> Problem,
) -> Result<(), Box<Problem>> {
    if unfiltered(run) {
        return Ok(());
    }
    store::amended(ctx, &mut |filters| {
        undone(filters, run, at).map_err(|(target, why)| Box::new(refused(&target, &why)))
    })
}

/// Whether `run` changed no filter.
fn unfiltered(run: &[&Change]) -> bool {
    !run.iter()
        .any(|change| matches!(change.kind, Kind::Filtered { .. }))
}

/// Every change of `run` made to a filter put back on `filters`, newest first, answering the
/// journal's entry of each.
///
/// # Errors
///
/// What cannot be put back, and why: the filter is not as the change left it, or two would be
/// left that cannot stand together.
fn undone(filters: &mut Filters, run: &[&Change], at: Instant) -> Result<Vec<Change>, Refused> {
    let mut entries = Vec::new();
    for change in run.iter().rev() {
        let Kind::Filtered {
            id,
            previous,
            current,
            ..
        } = &change.kind
        else {
            continue;
        };
        if filters.find(id).map(|kept| &kept.rule) != current.as_deref() {
            let why = "it is not as this change left it any more".to_owned();
            return Err((change.target.clone(), why));
        }
        let back = previous.as_deref().cloned();
        let (was, revision) = filters.settle(id, back.clone());
        entries.push(entry((at, UNDOING), id, was, back, revision));
    }
    match (checking::clash(filters), entries.first()) {
        (Some(why), Some(first)) => Err((first.target.clone(), why)),
        _ => Ok(entries),
    }
}

#[cfg(test)]
mod tests;
