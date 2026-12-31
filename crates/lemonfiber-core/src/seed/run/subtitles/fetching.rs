//! Fetching subtitles on the operator's word: for one item named, or for every item the
//! finder answers missing a wanted language, one fetch at a time across the household.

use lemonfiber_contract::capabilities::subtitles::fetch;

use super::super::curating::curated;
use super::super::Ctx;
use super::{takes, Watching};
use crate::config::held::Hold;
use crate::model::{FetchOutcome, ItemFetched};
use crate::ports::service::Pipeline as _;
use crate::ports::service::{Failure, SubtitleLanguages, SubtitledItem, SubtitlesFetched};
use crate::wiring::Fillers;

/// Where the hold a fetch takes while it runs is kept: nothing without an environment file.
pub(super) fn hold_path(ctx: &Ctx) -> Option<std::path::PathBuf> {
    crate::app::targets::beside_env(ctx, crate::config::paths::SUBTITLES_FETCH)
}

/// Whether a fetch is running now.
pub(super) fn running(ctx: &Ctx) -> bool {
    hold_path(ctx).is_some_and(|path| crate::config::held::taken_elsewhere(&path))
}

/// Fetch `item`, or every item `finder` answers missing a language of `profile`, each a
/// fetch of its own: nothing where another fetch is running, and on a rehearsal the fetches
/// a real run would ask for, asking none.
///
/// # Errors
///
/// Where the finder does not answer which items are missing a language.
pub(super) async fn fetched_now(
    ctx: &Ctx,
    fillers: &Fillers,
    finder: &dyn fetch::Fills,
    watching: &Watching<'_>,
    item: Option<SubtitledItem>,
    profile: &SubtitleLanguages,
) -> Result<Vec<ItemFetched>, super::proving::Unanswered> {
    let _hold = match (ctx.dry_run, hold_path(ctx)) {
        (false, Some(path)) => match Hold::tried(&path) {
            Some(hold) => Some(hold),
            None => return Ok(Vec::new()),
        },
        _ => None,
    };
    let items = match item {
        Some(item) => vec![as_answered(ctx, fillers, watching, item).await],
        None => super::proving::wanting(&finder.missing().await?, profile).collect(),
    };
    let mut fetched = Vec::new();
    for item in items {
        let outcome = if !watching
            .curators
            .iter()
            .any(|(_, which, _)| *which == item.which)
        {
            FetchOutcome::Unanswered {
                why: unwatched(&item),
            }
        } else if !takes(watching.asker, &item.id) {
            FetchOutcome::Unanswered {
                why: untaken(&item),
            }
        } else if ctx.dry_run {
            FetchOutcome::Rehearsed
        } else {
            outcome(finder.fetch(item.clone()).await)
        };
        fetched.push(ItemFetched { item, outcome });
    }
    Ok(fetched)
}

/// A fetch's answer, as a report shows it.
pub(super) fn outcome(answer: Result<SubtitlesFetched, Failure>) -> FetchOutcome {
    match answer {
        Ok(fetched) => FetchOutcome::Fetched {
            placed: fetched.placed,
            unfound: fetched.unfound,
        },
        Err(failure) => FetchOutcome::Unanswered {
            why: failure.to_string(),
        },
    }
}

/// `item` named by the id a curator `watching` names answered for it, where the finder takes
/// only an id its curator answered as an integer and such a curator holds one by that id;
/// otherwise `item` as named.
async fn as_answered(
    ctx: &Ctx,
    fillers: &Fillers,
    watching: &Watching<'_>,
    item: SubtitledItem,
) -> SubtitledItem {
    if takes(watching.asker, &item.id) {
        return item;
    }
    for (curator, which, _) in &watching.curators {
        if *which != item.which {
            continue;
        }
        let Some(curate) = curated(ctx, fillers, curator).await else {
            continue;
        };
        let Ok(held) = curate.library((*which).into()).await else {
            continue;
        };
        if let Some(found) = held.into_iter().find(|found| found.id == item.id) {
            return SubtitledItem {
                id: found.id,
                ..item
            };
        }
    }
    item
}

/// Why an item the finder cannot be handed the id of is not fetched.
fn untaken(item: &SubtitledItem) -> String {
    format!(
        "the finder speaks subtitles.fetch below minor {}, which takes only an \
         id a curator answered as an integer, and no curator it watches answers {} item {} as \
         one",
        crate::app::needing::TEXT_IDS.from,
        item.which.media_type(),
        item.id
    )
}

/// Why an item of a kind no watched curator files is not fetched.
fn unwatched(item: &SubtitledItem) -> String {
    format!(
        "the finder watches no curator filing {}",
        item.which.media_type()
    )
}
