//! A member's own viewing history, answered to that member alone, and their hiding it.

use super::record::{self, Play};
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::{Completion, HistoryState, ViewingHistoryReport, WatchedPlay};

/// From this percent of its runtime on, a play is finished.
const FINISHED: u64 = 90;

/// The viewing history of the member whose account the media server files under `member`.
///
/// # Errors
///
/// Where the record cannot be read.
pub(crate) fn watched(ctx: &Ctx, member: &str) -> Result<ViewingHistoryReport, Box<Problem>> {
    let begins = super::horizon(ctx)?;
    let state = if !crate::settings::member_history(ctx) {
        HistoryState::Off
    } else if record::hidden(ctx)?.contains(member) {
        HistoryState::Hidden
    } else {
        HistoryState::Kept
    };
    let mut plays = Vec::new();
    if state == HistoryState::Kept {
        for on in record::days(ctx) {
            plays.extend(
                record::day(ctx, on)?
                    .plays
                    .values()
                    .filter(|play| play.account.as_deref() == Some(member))
                    .filter_map(watched_play),
            );
        }
        plays.sort_by_key(|play| std::cmp::Reverse(play.watched));
    }
    Ok(ViewingHistoryReport {
        state,
        begins,
        plays,
        rehearsed: ctx.dry_run,
    })
}

/// Hide the history of the member the media server files under `member`, or show it again,
/// and answer it as it then stands.
///
/// # Errors
///
/// Where the record cannot be read or written.
pub(crate) fn hidden(
    ctx: &Ctx,
    member: &str,
    hide: bool,
) -> Result<ViewingHistoryReport, Box<Problem>> {
    if !ctx.dry_run {
        let mut hidden = record::hidden(ctx)?;
        let changed = if hide {
            hidden.insert(member.to_owned())
        } else {
            hidden.remove(member)
        };
        if changed {
            record::keep_hidden(ctx, &hidden)?;
        }
    }
    watched(ctx, member)
}

/// One play as its member reads it, where it holds what it was of.
fn watched_play(play: &Play) -> Option<WatchedPlay> {
    let item = play.item.as_ref()?;
    Some(WatchedPlay {
        title: item.title.clone(),
        series: item.series.clone(),
        episode: item.episode,
        medium: item.medium,
        watched: play.started,
        completion: completion(play.furthest, play.runtime),
    })
}

/// How far through a play got, from the furthest position heard over the runtime.
pub(crate) fn completion(furthest: Option<u64>, runtime: Option<u64>) -> Completion {
    match (furthest, runtime.filter(|runtime| *runtime > 0)) {
        (Some(furthest), Some(runtime)) => {
            let percent = furthest.saturating_mul(100) / runtime;
            if percent >= FINISHED {
                Completion::Finished
            } else {
                Completion::Partly {
                    percent: u8::try_from(percent).unwrap_or(u8::MAX),
                }
            }
        }
        _ => Completion::Unknown,
    }
}
