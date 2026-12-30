//! The filters as they read: what the watcher holds beside what lemonfiber keeps, and what of
//! that is still to be done in the watcher.

use super::handing::{on, still_on};
use super::store::{self, KeptRule, SwitchedOff};
use super::{DraftedFilter, DraftedLimit, Holds, Seen};
use crate::app::Ctx;
use crate::instant::Instant;
use crate::model::{FilterKept, FilterLeaving, OriginalRead, OriginalState};
use crate::ports::service::{
    AnnounceChoices, AnnounceFilter, Announcing, CapPer, Failure, GrabCap, HandedFilter,
};

/// What `watcher` holds, which a filter is checked against.
///
/// # Errors
///
/// Where it does not answer or refuses.
pub(crate) async fn holds_of(watcher: &dyn Announcing) -> Result<Holds, Failure> {
    let choices: AnnounceChoices = watcher.choices().await?;
    let filters = watcher.filters().await?;
    Ok(Holds {
        choices,
        filters: filters.into_iter().map(seen).collect(),
    })
}

/// `filter`, as far as keeping one asks of it.
fn seen(filter: AnnounceFilter) -> Seen {
    let limit = filter.cap.and_then(limit_of);
    let set = filter.set;
    let (id, revision, ours, beyond) = set
        .as_ref()
        .map(|set| {
            let beyond = usize::try_from(set.beyond).unwrap_or(usize::MAX);
            let ours = set.made_as.is_some();
            (set.id.clone(), set.revision.clone(), ours, beyond)
        })
        .unwrap_or_default();
    let (trackers, wants, priority) = set
        .map(|set| (set.trackers, set.wants, set.priority))
        .unwrap_or_default();
    Seen {
        id,
        drafted: DraftedFilter {
            name: filter.name,
            enabled: filter.enabled,
            trackers,
            destination: filter.destination,
            limit,
            wants,
            priority,
        },
        revision,
        ours,
        beyond,
    }
}

/// `cap` as a limit is given, where its window is an hour, a day or a week.
fn limit_of(cap: GrabCap) -> Option<DraftedLimit> {
    [CapPer::Hour, CapPer::Day, CapPer::Week]
        .into_iter()
        .find(|per| window(*per) == cap.window)
        .map(|per| DraftedLimit {
            grabs: cap.grabs.into(),
            per: super::checking::per_word(per),
        })
}

/// How long the window `per` names is, in seconds.
const fn window(per: CapPer) -> u32 {
    match per {
        CapPer::Hour => 3_600,
        CapPer::Day => 86_400,
        CapPer::Week => 604_800,
    }
}

/// Each filter lemonfiber keeps as the operator reads it, with the filter itself where the
/// watcher holds none of it: `held` is what the watcher answered, none where it did not.
pub(crate) fn own(ctx: &Ctx, held: Option<&[AnnounceFilter]>) -> Vec<(FilterKept, AnnounceFilter)> {
    store::kept(ctx)
        .map(|kept| {
            kept.iter()
                .map(|one| (read(one, held), unheld(one)))
                .collect()
        })
        .unwrap_or_default()
}

/// How `kept` reads beside what the watcher `held`.
fn read(kept: &KeptRule, held: Option<&[AnnounceFilter]>) -> FilterKept {
    let original = kept.rule.original.as_ref().map(|original| OriginalRead {
        id: original.id.clone(),
        name: original.name.clone(),
        state: match (kept.original, held.map(|held| on(held, &original.id))) {
            (Some(SwitchedOff::Owed), _) => OriginalState::Owed,
            (_, None) => OriginalState::Unread,
            (_, Some(None)) => OriginalState::Gone,
            (_, Some(Some(true))) => OriginalState::On,
            (_, Some(Some(false))) => OriginalState::Off,
        },
    });
    let waits = kept.rule.original.as_ref().filter(|_| !kept.may_work());
    FilterKept {
        rule: HandedFilter::from(&kept.rule),
        id: kept.rule.id.clone(),
        revision: kept.revision.clone(),
        handed_over: kept.handed_over(),
        why: waits
            .map(|original| still_on(&kept.rule.name, &original.name))
            .or_else(|| kept.refused.clone()),
        put_back: kept.put_back.map(Instant::from_seconds),
        original,
    }
}

/// `kept`, as a watcher that holds none of it would answer it.
fn unheld(kept: &KeptRule) -> AnnounceFilter {
    AnnounceFilter {
        name: kept.rule.name.clone(),
        enabled: kept.rule.enabled,
        destination: kept.rule.destination.clone(),
        cap: Some(GrabCap {
            grabs: kept.rule.cap.grabs,
            window: window(kept.rule.cap.per),
        }),
        grabs: 0,
        capped: false,
        last_matched: None,
        set: None,
    }
}

/// Whether lemonfiber keeps a filter, or has something still to do in the watcher for one.
pub(crate) fn concerned(ctx: &Ctx) -> bool {
    store::kept(ctx).map_or(true, |kept| kept.concern_the_watcher())
}

/// The id lemonfiber gave `filter`, where it handed it to the watcher.
pub(crate) fn seen_as(filter: &AnnounceFilter) -> Option<&str> {
    filter.set.as_ref()?.made_as.as_deref()
}

/// Each filter lemonfiber no longer keeps with something still to do in the watcher.
pub(crate) fn waiting(ctx: &Ctx) -> Vec<FilterLeaving> {
    store::kept(ctx)
        .map(|kept| {
            let leaving = kept.leaving().iter();
            leaving
                .map(|one| FilterLeaving {
                    id: one.id.clone(),
                    name: one.name.clone(),
                    gone: one.gone,
                    original: one
                        .back
                        .as_ref()
                        .filter(|back| back.was_on)
                        .map(|back| back.name.clone()),
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
