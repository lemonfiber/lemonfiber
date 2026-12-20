//! A subtitle flagged as wrong, for an item found by its catalogue reference.
//!
//! The item is the one a curator the finder answers watching, at the address the stack
//! reaches it on, files under that reference, so its id is the finder's to act on. Where
//! no such curator files exactly one item under it, or the finder refuses, nothing is
//! flagged.

use super::super::curating::curated;
use super::{finder, takes, watched_at, watching, Ctx};
use crate::model::SubtitleFlagging;
use crate::ports::media::Kind;
use crate::ports::service::Pipeline as _;
use crate::ports::service::{EpisodeNumbers, SubtitleFlag, SubtitledItem};
use crate::wiring::Fillers;

/// A title as a curator's catalogue names it: a film by its `TMDB` id, an episode by its
/// series' `TheTVDB` id with its season and number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Referenced {
    /// The kind of video it is filed as.
    pub(crate) which: Kind,
    /// Its catalogue reference.
    pub(crate) reference: i64,
    /// The one episode meant, for a series.
    pub(crate) episode: Option<EpisodeNumbers>,
}

/// Why a subtitle was not flagged, which the member is never told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unflagged;

/// Flag the subtitle placed in `language` for `wanted`, in the stack as installed.
///
/// # Errors
///
/// [`Unflagged`] where the stack cannot be read, and as [`flag_with`] says.
pub(crate) async fn flag_subtitle(
    ctx: &Ctx,
    wanted: Referenced,
    language: &str,
) -> Result<SubtitleFlagging, Unflagged> {
    let (_, _, fillers) = super::super::read_managed(ctx).map_err(|_| Unflagged)?;
    flag_with(ctx, &fillers, wanted, language).await
}

/// Flag the subtitle placed in `language` for `wanted`, of the finder `fillers` names: each
/// placed in that language is flagged, and none placed is answered as such. A rehearsal
/// asks what was placed and flags nothing.
///
/// # Errors
///
/// [`Unflagged`] where there is no finder or it cannot be asked, where no curator it
/// answers watching files exactly one item under the reference, and where the finder does
/// not answer what it placed or refuses a flag.
async fn flag_with(
    ctx: &Ctx,
    fillers: &Fillers,
    wanted: Referenced,
    language: &str,
) -> Result<SubtitleFlagging, Unflagged> {
    let watching = watching(fillers).into_iter().next().ok_or(Unflagged)?;
    let finder = finder(ctx, watching.asker).await.ok_or(Unflagged)?;
    let finder = finder.as_ref();
    let mut filed = Vec::new();
    for (curator, which, at) in &watching.curators {
        if *which != wanted.which || !watched_at(finder, *which, at).await {
            continue;
        }
        let Some(curate) = curated(ctx, fillers, curator).await else {
            continue;
        };
        let Ok(items) = curate.library((*which).into()).await else {
            continue;
        };
        filed.extend(
            items
                .into_iter()
                .filter(|item| item.reference == Some(wanted.reference))
                .map(|item| item.id),
        );
    }
    let Ok([id]) = <[_; 1]>::try_from(filed) else {
        return Err(Unflagged);
    };
    if !takes(watching.asker, &id) {
        return Err(Unflagged);
    }
    let item = SubtitledItem {
        which: wanted.which,
        id,
        episode: wanted.episode,
    };
    let wrong: Vec<_> = finder
        .placed(item.clone())
        .await
        .map_err(|_| Unflagged)?
        .into_iter()
        .filter(|placement| placement.language == language)
        .collect();
    if wrong.is_empty() {
        return Ok(SubtitleFlagging::NonePlaced);
    }
    if !ctx.dry_run {
        for placement in wrong {
            finder
                .flag(&SubtitleFlag {
                    item: item.clone(),
                    placement,
                })
                .await
                .map_err(|_| Unflagged)?;
        }
    }
    Ok(SubtitleFlagging::Looking)
}

#[cfg(test)]
mod tests;
