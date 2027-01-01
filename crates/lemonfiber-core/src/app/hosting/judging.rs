//! Whether a hosted job still wakes, judged from what it keeps of its wakes.
//!
//! Only time this machine was awake for counts: a laptop shut for the night, a machine
//! switched off and a clock set to another time are none of them a job that stopped. Where
//! that time cannot be told, the job is not known to wake, which is neither late nor on
//! time.

use crate::app::Ctx;
use crate::app::watcher::covering::{JOBS, Job};
use crate::instant::Instant;
use crate::model::{HostedWakes, MissedWake, WakesState};

use super::super::command::Hostable;
use super::waking::{self, Kept, Moment};

/// What is said of a job that kept nothing.
const NOTHING_KEPT: &str = "it has kept nothing of its wakes since it was installed";

/// What is said of a job whose record cannot be read.
const UNREADABLE: &str = "what it keeps of its wakes cannot be read";

/// What is said where this machine's clock reads earlier than the job's last wake.
const SET_BACK: &str = "this machine's clock reads earlier than its last wake";

/// A job's wakes, and why it is not known whether they are on time where it is not.
pub(crate) struct Judged {
    /// What a reading answers.
    pub(crate) wakes: HostedWakes,
    /// Why its state is not known.
    pub(crate) unknown: Option<String>,
}

/// The job `what` is, where it wakes on a rhythm.
pub(super) fn job(what: Hostable) -> Option<Job> {
    JOBS.into_iter().find(|job| job.hosted == what)
}

/// How `what` wakes, or nothing where it does not wake on a rhythm.
pub(crate) async fn judged(ctx: &Ctx, what: Hostable) -> Option<Judged> {
    let job = job(what)?;
    let read = waking::read(ctx, job);
    let readable = read.is_ok();
    let kept = read.unwrap_or_default();
    let state = if readable {
        standing(ctx, job, &kept).await
    } else {
        Err(UNREADABLE.to_owned())
    };
    let (state, unknown) = match state {
        Ok(state) => (state, None),
        Err(why) => (WakesState::Unknown, Some(why)),
    };
    Some(Judged {
        wakes: HostedWakes {
            every_s: job.every_s,
            grace_s: job.slack_s,
            state,
            started: kept.started.map(|moment| moment.at),
            last_completed: kept.completed.map(|moment| moment.at),
            missed: kept.missed.map(|missed| MissedWake {
                at: missed.at,
                why: missed.why,
            }),
        },
        unknown,
    })
}

/// Whether `job` is on time by what it `kept`, or why that is not known.
///
/// The plain clock is asked first and is enough where it reads within the job's rhythm and
/// grace. Only a job it reads late has the machine asked how long it was awake, since the
/// last wake this run completed or, where it completed none, since it began: a wake of an
/// earlier run is kept without how long the machine had been awake at it.
async fn standing(ctx: &Ctx, job: Job, kept: &Kept) -> Result<WakesState, String> {
    let allowed = job.every_s.saturating_add(job.slack_s);
    let now = ctx.stamp();
    let newest = kept
        .completed
        .filter(|moment| moment.awake.is_some())
        .or(kept.started);
    let kept: Vec<Moment> = [kept.started, kept.completed]
        .into_iter()
        .flatten()
        .collect();
    if kept.is_empty() {
        return Err(NOTHING_KEPT.to_owned());
    }
    if kept
        .iter()
        .any(|moment| moment.at <= now && now.since(moment.at) <= allowed)
    {
        return Ok(WakesState::OnTime);
    }
    let awake = ctx.started.awake().await;
    let elapsed = match newest.and_then(|moment| lived(awake, moment)) {
        Some(elapsed) => elapsed,
        None => plainly(ctx, &kept, now).await?,
    };
    Ok(if elapsed > allowed {
        WakesState::Late
    } else {
        WakesState::OnTime
    })
}

/// The seconds this machine has been awake since `moment`, where it says at both. One that
/// says less than it did then has restarted since, and has been awake for what it says.
fn lived(awake: Option<u64>, moment: Moment) -> Option<u64> {
    let (now, then) = (awake?, moment.awake?);
    Some(now.checked_sub(then).unwrap_or(now))
}

/// The seconds from the latest of `kept` to `now` by the plain clock, less those the
/// machine says it was not awake for.
async fn plainly(ctx: &Ctx, kept: &[Moment], now: Instant) -> Result<u64, String> {
    let latest = kept
        .iter()
        .map(|moment| moment.at)
        .max()
        .filter(|latest| *latest <= now)
        .ok_or_else(|| SET_BACK.to_owned())?;
    let away = ctx
        .started
        .not_awake(latest.seconds(), now.seconds())
        .await?;
    Ok(now.since(latest).saturating_sub(away))
}

#[cfg(test)]
mod tests;
