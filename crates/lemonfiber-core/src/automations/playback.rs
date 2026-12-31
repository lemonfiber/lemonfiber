//! Playback statistics: the core's own record of what is played on the media server, kept by
//! a hosted recorder from `media.serve`'s `sessions` and `played`, proved by querying the
//! play recorded last back from the record, and read by the operator as whether it works and
//! never as what anybody watched.

use std::sync::Arc;

use futures_util::future::OptionFuture;
use lemonfiber_contract::capabilities::media::serve;

use super::kept;
use crate::app::ctx::Wakes;
use crate::app::hosting::waking::reason;
use crate::app::needing::Needed;
use crate::app::{Ctx, Hostable, Outcome};
use crate::error::Problem;
use crate::instant::Instant;
use crate::model::{
    PlaybackBackfill, PlaybackDay, PlaybackReporting, PlaybackState, PlaybackStatsReport, Proof,
    ProofState,
};

mod proving;
mod record;
mod recording;
#[cfg(test)]
mod tests;
mod watched;

pub(crate) use recording::WAKE;
pub(crate) use watched::{hidden, watched};

/// What the proof runs against.
const AGAINST: &str = "the play recorded last";

/// The operation a media server answers what is played on it from.
pub(super) const SESSIONS: Needed = Needed {
    capability: serve::CAPABILITY,
    major: serve::MAJOR,
    operation: "sessions",
};

/// What a playback-stats command asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackStatsAction {
    /// Show whether the record of viewing works.
    Show,
    /// Ask the recorder to backfill from the server's playback reporting at its next wake.
    Backfill,
    /// Prove the record: the play recorded last read back and held against the server.
    Prove,
    /// Record what is played, waking every 30 seconds for as long as it runs; on a
    /// rehearsal, nothing.
    Record,
}

/// Whether this stack runs playback statistics: a filler of `media.serve` declares the minor
/// `sessions` came at.
pub(crate) fn runs(fillers: &crate::wiring::Fillers) -> bool {
    SESSIONS.reached_at(crate::app::targets::declared(
        fillers,
        serve::CAPABILITY,
        serve::MAJOR,
    ))
}

/// Whether this stack runs playback statistics, and the media server asked over
/// `media.serve` where it does and can be asked.
async fn reached(ctx: &Ctx) -> (bool, Option<Arc<dyn serve::Fills>>) {
    if !crate::seed::run::settled_fillers(ctx).is_some_and(|fillers| runs(&fillers)) {
        return (false, None);
    }
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let serving = manifest
        .as_ref()
        .map(|manifest| crate::app::targets::serving(ctx, manifest));
    (true, OptionFuture::from(serving).await.flatten())
}

/// Answer a playback-stats command.
///
/// # Errors
///
/// Where the record cannot be read or written.
pub(crate) async fn answered(
    ctx: &Ctx,
    action: PlaybackStatsAction,
) -> Result<Outcome, Box<Problem>> {
    match action {
        PlaybackStatsAction::Show => {}
        PlaybackStatsAction::Backfill => {
            if !ctx.dry_run {
                record::keep_asked(ctx, true)?;
            }
        }
        PlaybackStatsAction::Prove => {
            let (_, server) = reached(ctx).await;
            let came_to = proving::proved(ctx, server.as_deref()).await;
            if !ctx.dry_run {
                proving::kept(ctx, came_to)?;
            }
        }
        PlaybackStatsAction::Record => {
            if !ctx.dry_run {
                recorded(ctx).await?;
            }
        }
    }
    let (runs, _) = reached(ctx).await;
    report(ctx, runs).await.map(Outcome::PlaybackStats)
}

/// Record for as long as the command runs: a wake every [`WAKE`].
///
/// # Errors
///
/// Where the record cannot be read or written.
async fn recorded(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let mut last = None;
    let mut wakes = Wakes::of(ctx, crate::app::watcher::covering::PLAYBACK).await;
    loop {
        rested(last).await;
        let began = tokio::time::Instant::now();
        last = Some(began);
        if let Some(now) = wakes.next().await {
            let woke = woken(&now, began).await;
            let why = woke.as_ref().err().map(|problem| reason(problem));
            wakes.came_to(&now, why).await;
            woke?;
        }
    }
}

/// Wait out what is left of a [`WAKE`] since the wake that began at `last`; not at
/// all before the first.
async fn rested(last: Option<tokio::time::Instant>) {
    if let Some(began) = last {
        tokio::time::sleep(WAKE.saturating_sub(began.elapsed())).await;
    }
}

/// One wake that began at `began`: the media server asked again, and a page of the backfill
/// every [`recording::PAGE_PAUSE`] while one is wanted and the wake has time left.
///
/// # Errors
///
/// Where the record cannot be read or written.
async fn woken(ctx: &Ctx, began: tokio::time::Instant) -> Result<(), Box<Problem>> {
    match reached(ctx).await {
        (_, Some(server)) => {
            recording::woke(ctx, server.as_ref()).await?;
            while began.elapsed() + recording::PAGE_PAUSE < WAKE
                && recording::paged(ctx, server.as_ref()).await?
            {
                tokio::time::sleep(recording::PAGE_PAUSE).await;
            }
        }
        (true, None) => recording::unheard(ctx)?,
        (false, None) => {}
    }
    Ok(())
}

/// Playback statistics as they stand.
///
/// # Errors
///
/// Where the record cannot be read.
async fn report(ctx: &Ctx, runs: bool) -> Result<PlaybackStatsReport, Box<Problem>> {
    let recorder = record::recorder(ctx)?;
    let asked = record::asked(ctx);
    let mut days = Vec::new();
    for on in record::days(ctx) {
        let totals = record::day(ctx, on)?.totals;
        days.push(PlaybackDay {
            day: on.to_string(),
            plays: totals.plays,
            seconds: totals.seconds,
        });
    }
    let proof = proof(ctx);
    let state = state(runs, &recorder, proof.state);
    Ok(PlaybackStatsReport {
        state,
        proof,
        hosted: crate::app::hosting::keeping(ctx, Hostable::Playback).await,
        last_heard: recorder.last_heard,
        backfill: PlaybackBackfill {
            reporting: recorder.reporting,
            horizon: horizon(ctx)?,
            reached: recorder.reached,
            done: recorder.done && !asked,
            asked,
        },
        keep_days: crate::settings::playback_keep_days(ctx),
        days,
        stale: runs && recorder.unanswered,
        rehearsed: ctx.dry_run,
    })
}

/// Where the statistics stand, from whether the stack runs them, what the recorder keeps of
/// itself and the proof.
fn state(runs: bool, recorder: &record::Recorder, proof: ProofState) -> PlaybackState {
    if !runs {
        PlaybackState::Unconfigured
    } else if recorder.unanswered {
        PlaybackState::Degraded
    } else if proof != ProofState::Working {
        PlaybackState::Verifying
    } else if recorder.reporting == PlaybackReporting::NotKept {
        PlaybackState::ForwardOnly
    } else if recorder.done && recorder.reporting == PlaybackReporting::Kept {
        PlaybackState::Backfilled
    } else {
        PlaybackState::Ingesting
    }
}

/// Where the history kept begins: the start of the oldest play held, or the instant the
/// recorder began listening where it is older; nothing where nothing is held or heard.
///
/// # Errors
///
/// Where the record cannot be read.
fn horizon(ctx: &Ctx) -> Result<Option<Instant>, Box<Problem>> {
    let listening = record::recorder(ctx)?.listening_since;
    let oldest = match record::days(ctx).first() {
        Some(on) => record::day(ctx, *on)?
            .plays
            .values()
            .map(|play| play.started)
            .min(),
        None => None,
    };
    Ok([listening, oldest].into_iter().flatten().min())
}

/// One play kept, as library cleanup reads it.
pub(crate) struct PlayKept {
    /// When it was last heard.
    pub(crate) heard: Instant,
    /// The account it played under; none while members' history is off.
    pub(crate) account: Option<String>,
    /// What it played; none while members' history is off.
    pub(crate) item: Option<crate::ports::service::PlayedItem>,
    /// Whether it was finished.
    pub(crate) finished: bool,
}

/// Every play kept, oldest day first, after the record itself was read.
///
/// # Errors
///
/// Where the record or a day of it cannot be read.
pub(crate) fn plays(ctx: &Ctx) -> Result<Vec<PlayKept>, Box<Problem>> {
    record::recorder(ctx)?;
    let mut plays = Vec::new();
    for on in record::days(ctx) {
        plays.extend(
            record::day(ctx, on)?
                .plays
                .into_values()
                .map(|play| PlayKept {
                    heard: play.heard,
                    finished: matches!(
                        watched::completion(play.furthest, play.runtime),
                        crate::model::Completion::Finished
                    ),
                    account: play.account,
                    item: play.item,
                }),
        );
    }
    Ok(plays)
}

/// The title of everything the record holds, with nothing of who played it or when.
///
/// # Errors
///
/// Where the record or a day of it cannot be read.
pub(crate) fn titles(ctx: &Ctx) -> Result<Vec<String>, Box<Problem>> {
    Ok(plays(ctx)?
        .into_iter()
        .filter_map(|play| play.item)
        .flat_map(|item| [Some(item.title), item.series])
        .flatten()
        .collect())
}

/// The proof of playback statistics, as the last proof left it.
pub(crate) fn proof(ctx: &Ctx) -> Proof {
    kept::proof(record::proved(ctx).as_ref(), AGAINST)
}

/// Let go of every play kept under a member, keeping each day's totals: members' history
/// was turned off.
///
/// # Errors
///
/// Where a day cannot be read or written.
pub(crate) fn turned_off(ctx: &Ctx) -> Result<(), Box<Problem>> {
    recording::unnamed(ctx)
}
