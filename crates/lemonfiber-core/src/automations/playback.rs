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
use crate::config::held::Hold;
use crate::error::Problem;
use crate::instant::Instant;
use crate::model::{
    HistoryDeletion, PlaybackBackfill, PlaybackDay, PlaybackReporting, PlaybackState,
    PlaybackStatsReport, Proof, ProofState,
};

mod backfill;
mod forgetting;
mod listening;
mod placing;
mod proving;
mod record;
mod recording;
#[cfg(test)]
mod tests;
mod watched;

pub(crate) use listening::Listening;
pub(crate) use placing::called;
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
    /// Delete the viewing history kept per member, or say how many plays that would take.
    Forget {
        /// Whether the operator agreed to it.
        confirm: bool,
    },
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

/// The media server asked over `media.serve`, where this stack runs playback statistics and it
/// can be asked.
pub(super) async fn server(ctx: &Ctx) -> Option<Arc<dyn serve::Fills>> {
    reached(ctx).await.1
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
    let mut forgetting = None;
    match action {
        PlaybackStatsAction::Show => {}
        PlaybackStatsAction::Forget { confirm } => {
            forgetting = Some(forgetting::forgotten(ctx, confirm)?);
        }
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
    let report = report(ctx, runs).await?;
    Ok(Outcome::PlaybackStats(PlaybackStatsReport {
        forgetting,
        ..report
    }))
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
/// every [`backfill::PAGE_PAUSE`] while one is wanted and the wake has time left.
///
/// # Errors
///
/// Where the record cannot be read or written.
async fn woken(ctx: &Ctx, began: tokio::time::Instant) -> Result<(), Box<Problem>> {
    match reached(ctx).await {
        (_, Some(server)) => {
            recording::woke(ctx, server.as_ref()).await?;
            while began.elapsed() + backfill::PAGE_PAUSE < WAKE
                && backfill::paged(ctx, server.as_ref()).await?
            {
                tokio::time::sleep(backfill::PAGE_PAUSE).await;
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
    for on in record::days(ctx)? {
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
        history_unread: crate::settings::members_history(ctx).err(),
        forgetting: None,
        deleted: deleted(ctx),
        deletion: if recorder.forgetting {
            Some(HistoryDeletion::CutOff)
        } else {
            recorder.deleted.map(|_| HistoryDeletion::Finished)
        },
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

/// Where the history kept begins: the start of the oldest play kept under a member, or of the
/// oldest day held where one on it is kept under nobody, or the instant the recorder began
/// listening where it is older; nothing where nothing is held or heard.
///
/// # Errors
///
/// Where the record cannot be read.
fn horizon(ctx: &Ctx) -> Result<Option<Instant>, Box<Problem>> {
    let listening = record::recorder(ctx)?.listening_since;
    let oldest = match record::days(ctx)?.first() {
        Some(on) => {
            let day = record::day(ctx, *on)?;
            let started = day.plays.values().map(|play| play.started);
            started.chain(day.unnamed).min()
        }
        None => None,
    };
    Ok([listening, oldest].into_iter().flatten().min())
}

/// One play kept under a member, as library cleanup reads it.
pub(crate) struct PlayKept {
    /// When it was last heard.
    pub(crate) heard: Instant,
    /// The account it played under.
    pub(crate) account: String,
    /// What it played.
    pub(crate) item: crate::ports::service::PlayedItem,
    /// The catalogue reference of the film, or of the series, as the media server placed it
    /// when it played.
    pub(crate) reference: Option<i64>,
    /// Whether it was finished.
    pub(crate) finished: bool,
}

/// Every play kept, as library cleanup reads it, and how far the record can be gone by.
pub(crate) struct Plays {
    /// Each kept under a member, oldest day first.
    pub(crate) named: Vec<PlayKept>,
    /// The start of the last day on which one may be missing or names no title.
    pub(crate) unsure: Option<Instant>,
    /// The last stretch nobody listened in, from and until, where that is what is unsure.
    pub(crate) unheard: Option<(Instant, Instant)>,
    /// Whether the recorder hears everything that is played.
    pub(crate) listening: Listening,
    /// How many times the history kept per member was deleted.
    pub(crate) deletions: u64,
}

/// When the history kept per member was last deleted, where it was and that can be read.
pub(crate) fn deleted(ctx: &Ctx) -> Option<Instant> {
    record::recorder(ctx).ok()?.deleted
}

/// How many times the history kept per member was deleted, where that can be read.
pub(crate) fn deletions(ctx: &Ctx) -> Option<u64> {
    Some(record::recorder(ctx).ok()?.deletions)
}

impl Ctx {
    /// How many times the history kept per member was deleted, for a surface that holds an answer
    /// naming what was played: once this moves, that answer is told no more.
    #[must_use]
    pub fn history_deletions(&self) -> u64 {
        deletions(self).unwrap_or_default()
    }
}

/// The record held until what is answered is let go of, so nothing is recorded or deleted
/// meanwhile; nothing held on a rehearsal, which writes nothing, nor where there is nowhere to
/// keep it.
///
/// # Errors
///
/// Where it cannot be held.
pub(crate) fn holding(ctx: &Ctx) -> Result<Option<Hold>, Box<Problem>> {
    let writes = !ctx.dry_run && record::at(ctx).is_some();
    writes.then(|| record::held(ctx)).transpose()
}

/// Every play kept, read while nothing is recorded or deleted.
///
/// # Errors
///
/// Where the record or a day of it cannot be held or read.
pub(crate) fn plays(ctx: &Ctx) -> Result<Plays, Box<Problem>> {
    let _held = holding(ctx)?;
    let recorder = record::recorder(ctx)?;
    let days = record::days(ctx)?;
    let mut plays = Plays {
        named: Vec::new(),
        unsure: recorder.unsure_until(&days),
        unheard: recorder.last_unheard(),
        listening: recorder.listening(ctx.stamp()),
        deletions: recorder.deletions,
    };
    for on in days {
        let day = record::day(ctx, on)?;
        plays.unsure = plays.unsure.max(day.unnamed);
        plays
            .named
            .extend(day.plays.into_values().map(|play| PlayKept {
                heard: play.heard,
                finished: watched::completion(play.furthest, play.runtime)
                    == crate::model::Completion::Finished,
                account: play.account,
                item: play.item,
                reference: play.reference,
            }));
    }
    plays.unheard = plays
        .unheard
        .filter(|(_, until)| plays.unsure == Some(record::day_of(*until)));
    Ok(plays)
}

/// Take the member the media server files under `account` out of every play kept: each stays
/// in its day's totals alone, and none of theirs from before now is kept under them again.
/// Nothing on a rehearsal, nor where there is nowhere to keep one.
///
/// # Errors
///
/// Where the record cannot be held, listed, read or written, or a day of it is left because it
/// cannot be read.
pub(crate) fn taken_out(ctx: &Ctx, account: &str) -> Result<(), Box<Problem>> {
    let held = holding(ctx)?;
    if held.is_none() {
        return Ok(());
    }
    let mut recorder = record::recorder(ctx)?;
    recorder.took_out(account, ctx.stamp());
    recorder.unname_member(account);
    record::keep_recorder(ctx, &recorder)?;
    let mut hidden = record::hidden(ctx)?;
    if hidden.remove(account) {
        record::keep_hidden(ctx, &hidden)?;
    }
    let mut unread = Ok(());
    for on in record::days(ctx)? {
        match record::day(ctx, on) {
            Ok(day) => {
                let (day, plays) = day.without(&|play| play.account == account);
                if plays > 0 {
                    record::keep_day(ctx, on, &day)?;
                }
            }
            Err(problem) => unread = Err(problem),
        }
    }
    unread
}

/// The proof of playback statistics, as the last proof left it.
pub(crate) fn proof(ctx: &Ctx) -> Proof {
    kept::proof(record::proved(ctx).as_ref(), AGAINST)
}
