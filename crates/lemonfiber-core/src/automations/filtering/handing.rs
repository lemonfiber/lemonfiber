//! The filters kept, handed to the watcher: whole, one hand-over at a time, and never with a
//! filter and the one it was made from both working.
//!
//! The one a filter was made from is off before that filter is handed over, and is switched on
//! again only once the watcher answered that the filter made from it is gone. A step the
//! watcher did not answer stays kept as still to do, and the next hand-over takes it.

use std::time::Duration;

use super::store::{self, Filters, SwitchedOff};
use crate::app::Ctx;
use crate::config::held::Hold;
use crate::config::paths::ANNOUNCE_FILTERS;
use crate::ports::service::{
    AnnounceFilter, Announcing, FilterSettled, HandedFilter, HandedFilters, OriginalSwitch,
    SettledFilter,
};

/// The file a hand-over holds while it runs.
const TURN: &str = "announce-filters.handing";

/// How often a hand-over looks whether the one before it ended.
const TURN_LOOK: Duration = Duration::from_millis(100);

/// The longest a hand-over waits for its turn: past one that waits for the watcher's answer.
const TURN_WAIT: Duration = Duration::from_secs(150);

/// What a hand-over came to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Settling {
    /// Whether it changed anything in the watcher, or would where it is a rehearsal.
    pub(crate) changed: bool,
    /// Why some of it is still to be done, or none where all of it is.
    pub(crate) short: Option<String>,
    /// Each filter one was made from that no longer stands as the take-over left it, by its
    /// name, with how it stands.
    pub(crate) astray: Vec<(String, String)>,
}

/// The turn to hand the filters of `ctx` over, waited for while another hand-over runs.
///
/// # Errors
///
/// Why there is none: nowhere to keep it, or the one before did not end in time.
pub(crate) async fn turn(ctx: &Ctx, wait: Duration) -> Result<Hold, String> {
    let at = crate::app::targets::beside_env(ctx, ANNOUNCE_FILTERS)
        .ok_or("there is nowhere to keep the filters")?
        .with_file_name(TURN);
    let asked = tokio::time::Instant::now();
    loop {
        if let Some(turn) = Hold::tried(&at) {
            return Ok(turn);
        }
        if asked.elapsed() >= wait {
            return Err("another hand-over of the filters did not end".to_owned());
        }
        tokio::time::sleep(TURN_LOOK).await;
    }
}

/// Hand every filter kept to `watcher`, and take each step still owed it; on a rehearsal, ask
/// it what that would change. None where nothing is kept or owed.
pub(crate) async fn handed(ctx: &Ctx, watcher: &dyn Announcing) -> Option<Settling> {
    let short = |why: String| {
        Some(Settling {
            short: Some(why),
            ..Settling::default()
        })
    };
    let kept = match now(ctx) {
        Ok(kept) => kept,
        Err(why) => return short(why),
    };
    if !kept.concern_the_watcher() {
        return None;
    }
    if ctx.dry_run {
        return Some(settled(ctx, watcher, &kept).await.map_or_else(
            |why| Settling {
                short: Some(why),
                ..Settling::default()
            },
            |settled| Settling {
                changed: changing(&settled),
                ..Settling::default()
            },
        ));
    }
    let turn = match turn(ctx, TURN_WAIT).await {
        Ok(turn) => turn,
        Err(why) => return short(why),
    };
    let came_to = in_turn(ctx, watcher).await;
    drop(turn);
    Some(came_to.unwrap_or_else(|why| Settling {
        short: Some(why),
        ..Settling::default()
    }))
}

/// The filters kept, as the record holds them now.
fn now(ctx: &Ctx) -> Result<Filters, String> {
    store::kept(ctx).map_err(|problem| problem.summary)
}

/// The hand-over itself, in the order that never has a filter and its original both working.
async fn in_turn(ctx: &Ctx, watcher: &dyn Announcing) -> Result<Settling, String> {
    let mut short = originals_off(ctx, watcher, &now(ctx)?).await;
    let kept = now(ctx)?;
    let settled = settled(ctx, watcher, &kept).await?;
    let at = ctx.seconds();
    store::noted(ctx, |filters| filters.answered(&kept, &settled, at));
    let refused = settled.iter().find_map(|one| match &one.came_to {
        FilterSettled::Refused { why } => Some(why.clone()),
        _ => None,
    });
    short = short.or(refused);
    let on = originals_on(ctx, watcher, &now(ctx)?).await;
    Ok(Settling {
        changed: changing(&settled),
        short: short.or(on),
        astray: astray(watcher, &now(ctx)?).await,
    })
}

/// Hand `watcher` every filter of `kept` that may work, each whole.
async fn settled(
    ctx: &Ctx,
    watcher: &dyn Announcing,
    kept: &Filters,
) -> Result<Vec<SettledFilter>, String> {
    let given = HandedFilters {
        dry_run: ctx.dry_run,
        filters: kept
            .iter()
            .filter(|one| one.may_work())
            .map(|one| HandedFilter::from(&one.rule))
            .collect(),
    };
    watcher
        .use_filters(&given)
        .await
        .map_err(|failure| failure.to_string())
}

/// Whether `settled` changed anything.
fn changing(settled: &[SettledFilter]) -> bool {
    settled.iter().any(|one| {
        matches!(
            one.came_to,
            FilterSettled::Made | FilterSettled::PutBack | FilterSettled::Removed
        )
    })
}

/// Switch off each filter one of `kept` took over, where that is still owed, and look whether
/// each an undo waits for is off: why one is not known to be.
async fn originals_off(ctx: &Ctx, watcher: &dyn Announcing, kept: &Filters) -> Option<String> {
    let mut short = None;
    let awaited = |one: &store::KeptRule| one.original == Some(SwitchedOff::Awaited);
    let held = if kept.iter().any(awaited) {
        let answered = watcher.filters().await;
        answered.map_err(|failure| failure.to_string())
    } else {
        Ok(Vec::new())
    };
    for one in kept.iter() {
        let Some(original) = one.rule.original.as_ref() else {
            continue;
        };
        let off = match one.original {
            Some(SwitchedOff::Owed) => {
                let switch = OriginalSwitch {
                    id: original.id.clone(),
                    enabled: false,
                    made_into: one.rule.id.clone(),
                };
                watcher
                    .switch_original(&switch)
                    .await
                    .map(|standing| !standing.there || !standing.enabled)
                    .map_err(|failure| failure.to_string())
            }
            Some(SwitchedOff::Awaited) => held
                .as_ref()
                .map(|filters| !on(filters, &original.id).unwrap_or(false))
                .map_err(Clone::clone),
            Some(SwitchedOff::Done) | None => continue,
        };
        match off {
            Ok(true) => {
                store::noted(ctx, |filters| {
                    filters.originally(&one.rule.id, SwitchedOff::Done);
                });
            }
            Ok(false) => short = Some(still_on(&one.rule.name, &original.name)),
            Err(why) => short = Some(why),
        }
    }
    short
}

/// Why the filter `name` does not work while the one it was made from, `original`, is on.
pub(super) fn still_on(name: &str, original: &str) -> String {
    format!(
        "{name} grabs nothing while {original}, which it was made from, is on: switch that one \
         off in the watcher's own screen"
    )
}

/// Whether the filter somebody made in the watcher's own screen that it holds as `id` is on;
/// none where it holds none.
pub(super) fn on(filters: &[AnnounceFilter], id: &str) -> Option<bool> {
    filters
        .iter()
        .find(|one| {
            let set = one.set.as_ref();
            set.is_some_and(|set| set.made_as.is_none() && set.id == id)
        })
        .map(|one| one.enabled)
}

/// Switch on again each filter whose copy an undo took away, once the watcher answered that
/// the copy is gone: why one was not.
async fn originals_on(ctx: &Ctx, watcher: &dyn Announcing, kept: &Filters) -> Option<String> {
    let mut short = None;
    let gone = kept.leaving().iter().filter(|one| one.gone);
    for (one, original) in gone.filter_map(|one| Some((one, one.back.as_ref()?))) {
        let switch = OriginalSwitch {
            id: original.id.clone(),
            enabled: true,
            made_into: one.id.clone(),
        };
        match watcher.switch_original(&switch).await {
            Ok(standing) if standing.enabled || !standing.there => {
                store::noted(ctx, |filters| filters.given_back(&one.id));
            }
            Ok(_) => short = Some(format!("{} was not switched on again", original.name)),
            Err(failure) => short = Some(failure.to_string()),
        }
    }
    short
}

/// Each filter one of `kept` was made from that is on again or gone since it was switched off,
/// by its name, with how it stands.
async fn astray(watcher: &dyn Announcing, kept: &Filters) -> Vec<(String, String)> {
    let taken = || {
        kept.iter()
            .filter(|one| one.original == Some(SwitchedOff::Done))
            .filter_map(|one| Some((&one.rule.name, one.rule.original.as_ref()?)))
    };
    if taken().next().is_none() {
        return Vec::new();
    }
    let Ok(filters) = watcher.filters().await else {
        return Vec::new();
    };
    taken()
        .filter_map(|(name, original)| {
            let how = match on(&filters, &original.id) {
                Some(false) => return None,
                Some(true) => format!(
                    "it is on again in the watcher's own screen, so it and {name}, which was \
                     made from it, both grab"
                ),
                None => "it is gone from the watcher's own screen".to_owned(),
            };
            Some((original.name.clone(), how))
        })
        .collect()
}

#[cfg(test)]
mod tests;
