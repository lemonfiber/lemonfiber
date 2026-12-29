//! Proving a subtitle finder's wiring from its own answers: the providers it uses, every
//! curator it watches, the language profile, and a test fetch for an item the core picks
//! from what a watched curator holds a file of. The last test fetch is kept, so a read
//! shows the proof without fetching again.

use std::collections::{BTreeMap, BTreeSet};

use crate::ports::service::Pipeline as _;
use lemonfiber_contract::capabilities::subtitles::fetch;
use serde::{Deserialize, Serialize};

use super::super::Ctx;
use super::handing::{self, Skipped};
use super::Watching;
use crate::instant::Instant;
use crate::model::ItemFetched;
use crate::ports::media::Kind;
use crate::ports::service::{
    CuratorId, Failure, MissingSubtitles, SubtitleLanguages, SubtitledItem, SubtitlesFetched,
    UnfoundSubtitle,
};
use crate::wiring::Fillers;

/// What one finder's last test fetch came to, and when it ran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Proved {
    /// When it ran, in whole Unix seconds.
    pub(crate) checked: u64,
    /// The language profile it was held to.
    pub(crate) languages: Vec<String>,
    /// What it came to.
    pub(crate) came_to: TestFetch,
}

/// What a test fetch came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum TestFetch {
    /// It placed a subtitle in a wanted language for the item.
    Placed {
        /// The item.
        item: SubtitledItem,
    },
    /// It placed none, or none could be made.
    Unplaced {
        /// The item, where one was picked.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item: Option<SubtitledItem>,
        /// Why, in the operator's words.
        why: String,
    },
}

/// A finder that did not answer, in its own words.
pub(super) struct Unanswered(pub(super) String);

impl From<Failure> for Unanswered {
    fn from(failure: Failure) -> Self {
        Self(failure.to_string())
    }
}

/// Hand `finder` each provider lemonfiber skips as refused once more, then keep in use each
/// that answers working and leave the rest out again, as [`handing::chosen`] picks them.
/// Nothing where none is skipped as refused.
///
/// # Errors
///
/// Where the finder does not answer.
pub(super) async fn rehanded(
    ctx: &Ctx,
    finder: &dyn fetch::Fills,
    opted: &[String],
) -> Result<(), Unanswered> {
    let skipped = handing::read_kept(ctx).skipped;
    if !skipped
        .values()
        .any(|why| matches!(why, Skipped::Refused { .. }))
    {
        return Ok(());
    }
    let offered = finder.providers().await?;
    let trial: BTreeMap<String, Skipped> = skipped
        .iter()
        .filter(|(_, why)| !matches!(why, Skipped::Refused { .. }))
        .map(|(name, why)| (name.clone(), why.clone()))
        .collect();
    let tried = handing::chosen(&offered, opted, &trial);
    finder.use_providers(&tried).await?;
    let answered = finder.providers().await?;
    let now = Instant::from_seconds(ctx.seconds());
    let chosen = handing::chosen(
        &answered,
        opted,
        &handing::remembered(skipped, &answered, now),
    );
    handing::update(ctx, move |held| {
        held.skipped = handing::remembered(std::mem::take(&mut held.skipped), &answered, now);
    })
    .await;
    if chosen != tried {
        finder.use_providers(&chosen).await?;
    }
    Ok(())
}

/// The item a test fetch is made for: one `finder` answers missing a language of `profile`
/// that a curator `watching` names holds a file of; nothing where none is.
///
/// # Errors
///
/// Where the finder does not answer which items are missing a language.
pub(super) async fn picked(
    ctx: &Ctx,
    fillers: &Fillers,
    finder: &dyn fetch::Fills,
    watching: &Watching<'_>,
    profile: &SubtitleLanguages,
) -> Result<Option<SubtitledItem>, Unanswered> {
    let missing = finder.missing().await?;
    let held = on_disk(ctx, fillers, watching).await;
    let item =
        wanting(&missing, profile).find(|item| held.contains(&(item.which, item.id.clone())));
    Ok(item)
}

/// Each item of `missing` that lacks a language of `profile`.
pub(super) fn wanting<'a>(
    missing: &'a [MissingSubtitles],
    profile: &'a SubtitleLanguages,
) -> impl Iterator<Item = SubtitledItem> + 'a {
    missing
        .iter()
        .filter(|lacking| {
            lacking
                .languages
                .iter()
                .any(|language| profile.codes.contains(language))
        })
        .map(|lacking| lacking.item.clone())
}

/// Make the test fetch for `item`, or say none could be picked, keep what it came to by
/// `finder_id`, and answer it as a fetch.
pub(super) async fn tested(
    ctx: &Ctx,
    finder_id: &str,
    finder: &dyn fetch::Fills,
    item: Option<SubtitledItem>,
    profile: &SubtitleLanguages,
) -> Option<ItemFetched> {
    let (came_to, fetched) = match item {
        None => (
            TestFetch::Unplaced {
                item: None,
                why: NOTHING_TO_FETCH.to_owned(),
            },
            None,
        ),
        Some(item) => {
            let answer = finder.fetch(item.clone()).await;
            let came_to = judged(item.clone(), &answer, profile);
            let outcome = super::fetching::outcome(answer);
            (came_to, Some(ItemFetched { item, outcome }))
        }
    };
    let proved = Proved {
        checked: ctx.seconds(),
        languages: profile.codes.clone(),
        came_to,
    };
    let id = finder_id.to_owned();
    handing::update(ctx, move |held| {
        held.proved.insert(id, proved);
    })
    .await;
    fetched
}

/// What a test fetch for `item` that came to `outcome` proves against `profile`.
fn judged(
    item: SubtitledItem,
    answer: &Result<SubtitlesFetched, Failure>,
    profile: &SubtitleLanguages,
) -> TestFetch {
    match answer {
        Ok(fetched)
            if fetched
                .placed
                .iter()
                .any(|placement| profile.codes.contains(&placement.language)) =>
        {
            TestFetch::Placed { item }
        }
        Ok(fetched) => TestFetch::Unplaced {
            item: Some(item),
            why: unfound_why(&fetched.unfound),
        },
        Err(failure) => TestFetch::Unplaced {
            item: Some(item),
            why: failure.to_string(),
        },
    }
}

/// What the proof says where no item a watched curator holds a file of lacks a wanted
/// language.
pub(super) const NOTHING_TO_FETCH: &str =
    "no item a watched curator holds a file of is missing a wanted language to fetch";

/// What the proof says where no test fetch has run.
pub(super) const NOT_RUN: &str = "no test fetch has run";

/// What the proof says where a test fetch placed nothing in a wanted language.
const PLACED_NONE: &str = "the test fetch placed no subtitle in a wanted language";

/// Why a test fetch placed nothing, with the finder's words where it gave any.
fn unfound_why(unfound: &[UnfoundSubtitle]) -> String {
    if unfound.is_empty() {
        return PLACED_NONE.to_owned();
    }
    let said: Vec<String> = unfound
        .iter()
        .map(|one| format!("{}: {}", one.language, one.why))
        .collect();
    format!("{PLACED_NONE} ({})", said.join("; "))
}

/// Every item a curator `watching` names holds a file of, by kind and the curator's own id,
/// as each answers `library`; an item it does not say it holds a file of is left out.
async fn on_disk(
    ctx: &Ctx,
    fillers: &Fillers,
    watching: &Watching<'_>,
) -> BTreeSet<(Kind, CuratorId)> {
    let mut held = BTreeSet::new();
    for (curator, which, _) in &watching.curators {
        let Some(curate) = super::super::curating::curated(ctx, fillers, curator).await else {
            continue;
        };
        let Ok(items) = curate.library((*which).into()).await else {
            continue;
        };
        held.extend(
            items
                .into_iter()
                .filter(|item| item.has_file == Some(true))
                .map(|item| (*which, item.id)),
        );
    }
    held
}

#[cfg(test)]
mod tests;
