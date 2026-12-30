//! A run of changes to the filters put back: judged on a copy of what is kept before any of
//! it is, and put back as one change of the record with its own entries in the journal.

use super::store::{self, Filters};
use super::{checking, entry, Seen, OPERATION};
use crate::app::putting_back::OPERATION as UNDOING;
use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::Instant;
use crate::journal::{Change, Kind};
use crate::ports::service::{AnnounceOriginal, AnnounceRule};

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

/// Put back every change of `run`, oldest first and stamped `named`, made to a filter, `at`
/// that moment, all of them or none.
///
/// # Errors
///
/// `refused` of the run, what cannot be put back and why, where the filters are no longer as they were
/// judged; or where they cannot be held, read, written or journalled.
pub(crate) fn refiltered(
    ctx: &Ctx,
    run: &[&Change],
    (at, named): (Instant, &str),
    refused: fn(&str, &str, &str) -> Problem,
) -> Result<(), Box<Problem>> {
    if unfiltered(run) {
        return Ok(());
    }
    store::amended(ctx, &mut |filters| {
        undone(filters, run, at).map_err(|(target, why)| Box::new(refused(named, &target, &why)))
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
        if let Some(original) = undoes_a_take_over(change) {
            filters.gives_back(id, original);
        }
        entries.push(entry((at, UNDOING), id, was, back, revision));
    }
    match (checking::clash(filters), entries.first()) {
        (Some(why), Some(first)) => Err((first.target.clone(), why)),
        _ => Ok(entries),
    }
}

/// The filter `change` took over, where putting it back undoes that take-over.
fn undoes_a_take_over(change: &Change) -> Option<&AnnounceOriginal> {
    match &change.kind {
        Kind::Filtered {
            previous: None,
            current: Some(made),
            ..
        } if change.operation == OPERATION => made.original.as_ref(),
        _ => None,
    }
}

/// What putting `run` back means for a filter somebody made in the watcher's own screen, by
/// its name, said before any of it is.
pub(crate) fn foretold(run: &[&Change]) -> Vec<(String, String)> {
    run.iter()
        .filter_map(|change| {
            let Kind::Filtered {
                previous, current, ..
            } = &change.kind
            else {
                return None;
            };
            let said = |original: &AnnounceOriginal, copy: &AnnounceRule| {
                let copy = &copy.name;
                let because = match (current, undoes_a_take_over(change), original.was_on) {
                    (Some(_), Some(_), true) => format!(
                        "{copy}, made from it, is removed, and it is switched on again in the \
                         watcher's own screen once {copy} is gone there"
                    ),
                    (Some(_), _, _) => format!(
                        "{copy}, made from it, is removed, and it stays as it is in the \
                         watcher's own screen"
                    ),
                    (None, _, _) => format!(
                        "{copy}, made from it, comes back, and grabs nothing while it is on in \
                         the watcher's own screen"
                    ),
                };
                (original.name.clone(), because)
            };
            match (previous, current) {
                (None, Some(made)) => Some(said(made.original.as_ref()?, made)),
                (Some(gone), None) => Some(said(gone.original.as_ref()?, gone)),
                _ => None,
            }
        })
        .collect()
}

/// Why `run` cannot be put back for what the watcher `holds`, with what it was made to: it
/// would leave a filter named like one somebody made there. None where every one can be.
pub(crate) fn held_elsewhere(ctx: &Ctx, run: &[&Change], holds: &[Seen]) -> Option<Refused> {
    let mut filters = store::kept(ctx).ok()?;
    undone(&mut filters, run, ctx.stamp()).ok()?;
    let changed = |id: &str| {
        run.iter()
            .any(|change| matches!(&change.kind, Kind::Filtered { id: own, .. } if own == id))
    };
    let mut rules = filters.iter().map(|kept| &kept.rule);
    rules.find_map(|rule| {
        let original = rule.original.as_ref().map(|original| original.id.as_str());
        (changed(&rule.id) && checking::held_as(&rule.name, holds, original)).then(|| {
            let why = format!(
                "it would leave a second filter named {}, beside one made in the watcher's own \
                 screen",
                rule.name
            );
            (rule.name.clone(), why)
        })
    })
}

#[cfg(test)]
mod tests;
