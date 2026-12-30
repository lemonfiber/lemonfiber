//! The filters lemonfiber keeps, asked of the watcher: a change made and handed over at once,
//! and how each reads beside what the watcher holds.

use lemonfiber_contract::capabilities::release::announce;

use super::unasked;
use crate::app::needing::MAKING_FILTERS;
use crate::app::{Ctx, FilterAction};
use crate::automations::filtering;
use crate::error::{Diagnose as _, Problem};
use crate::model::{AnnounceFiltered, FilterKept, FilterRead};
use crate::ports::service::{AnnounceFilter, Failure};
use crate::wiring::Filler;

/// Whether `filler` declares a minor that makes filters.
pub(super) fn reached(filler: &Filler) -> bool {
    MAKING_FILTERS.reached_at(declared(filler))
}

/// The minor `filler` declares of the contract filters are made over.
fn declared(filler: &Filler) -> Option<u32> {
    filler.declares(MAKING_FILTERS.capability, MAKING_FILTERS.major)
}

/// The failure of what `filler`'s plugin does not do yet, which it is not asked.
fn behind(filler: &Filler) -> Failure {
    Failure::Unsupported {
        service: filler.name.clone(),
        detail: format!(
            "it declares {} at minor {}, and {} came at minor {}",
            lemonfiber_contract::spoken(MAKING_FILTERS.capability, MAKING_FILTERS.major),
            declared(filler).unwrap_or_default(),
            MAKING_FILTERS.operation,
            MAKING_FILTERS.since().unwrap_or_default()
        ),
        behind: Some(filler.brought_by().unwrap_or(&filler.id).to_owned()),
    }
}

/// Do what `action` asks of a filter, checked against what `watcher` holds, and hand over what
/// it changed.
///
/// # Errors
///
/// Where the installed plugin makes no filters yet, or the change is refused or cannot be
/// kept.
pub(super) async fn commanded(
    ctx: &Ctx,
    filler: &Filler,
    watcher: Option<&announce::Adapter>,
    action: FilterAction,
) -> Result<AnnounceFiltered, Box<Problem>> {
    if !reached(filler) {
        return Err(Box::new(behind(filler).problem()));
    }
    let holds = match watcher {
        Some(watcher) => match filtering::holds_of(watcher).await {
            Err(failure @ Failure::Unsupported { .. }) => return Err(Box::new(failure.problem())),
            holds => holds.ok(),
        },
        None => None,
    };
    let came_to = filtering::commanded(ctx, action, holds.as_ref())?;
    if ctx.dry_run {
        return Ok(came_to);
    }
    Ok(match came_to {
        AnnounceFiltered::TakesOver { .. } | AnnounceFiltered::Unconfirmed { .. } => came_to,
        AnnounceFiltered::Kept {
            id,
            revision,
            takes_everything,
            original,
            ..
        } => {
            let short = rehanded(ctx, filler, watcher).await;
            let read = filtering::own(ctx, None).into_iter().map(|(kept, _)| kept);
            let kept = read.into_iter().find(|kept| kept.id == id);
            let handed_over = kept.as_ref().is_some_and(|kept| kept.handed_over);
            AnnounceFiltered::Kept {
                why: kept
                    .and_then(|kept| kept.why)
                    .or(short)
                    .filter(|_| !handed_over),
                id,
                revision,
                takes_everything,
                original,
                handed_over,
            }
        }
        AnnounceFiltered::Removed { id, name, .. } => {
            let short = rehanded(ctx, filler, watcher).await;
            let gone = |one: &crate::model::FilterLeaving| one.id != id || one.gone;
            let handed_over = filtering::waiting(ctx).iter().all(gone);
            AnnounceFiltered::Removed {
                why: short.filter(|_| !handed_over),
                id,
                name,
                handed_over,
            }
        }
    })
}

/// Hand the filters kept to `watcher`: why some of it is still to be done, or none where all
/// of it is or there is nothing to hand over.
pub(super) async fn rehanded(
    ctx: &Ctx,
    filler: &Filler,
    watcher: Option<&announce::Adapter>,
) -> Option<String> {
    if !reached(filler) {
        return Some(behind(filler).to_string());
    }
    match watcher {
        Some(watcher) => filtering::handed(ctx, watcher).await?.short,
        None => Some(unasked(filler)),
    }
}

/// `filters`, as the watcher answers them, each lemonfiber made read as it keeps it, and after
/// them each it `kept` that the watcher does not hold; `unanswered` is why the watcher was not
/// asked, where it was not.
pub(super) fn beside(
    filters: Vec<FilterRead>,
    mut kept: Vec<(FilterKept, AnnounceFilter)>,
    unanswered: Option<&str>,
) -> Vec<FilterRead> {
    let mut read: Vec<FilterRead> = filters
        .into_iter()
        .map(|one| {
            let made_as = filtering::seen_as(&one.filter);
            let own = kept.iter().position(|(own, _)| made_as == Some(&own.id));
            FilterRead {
                kept: own.map(|at| kept.remove(at).0),
                ..one
            }
        })
        .collect();
    read.extend(kept.into_iter().map(|(own, filter)| FilterRead {
        silent: false,
        unlimited: false,
        held: unanswered.map(|why| format!("nothing is grabbed through it: {why}")),
        kept: Some(own),
        filter,
    }));
    read
}

#[cfg(test)]
mod tests;
