//! What the recorder does at each wake: the sessions playing now folded into the record,
//! a page of the server's playback reporting taken where the backfill has not reached the
//! newest play, and whatever is older than the days kept let go.

use std::collections::btree_map::Entry;
use std::collections::BTreeMap;
use std::time::Duration;

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_manifest::Date;

use super::record::{self, Day, Play, Recorder};
use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::{Instant, DAY};
use crate::model::PlaybackReporting;
use crate::ports::service::{Played, Streaming};

/// How long the recorder sleeps between wakes.
pub(super) const WAKE: Duration = Duration::from_secs(30);

/// How long it pauses between two pages of a backfill.
pub(super) const PAGE_PAUSE: Duration = Duration::from_secs(5);

/// How many plays one page of a backfill asks for.
pub(super) const PAGE: u32 = 200;

/// How many seconds of a pause count as watched.
const PAUSE_COUNTED: u64 = 600;

/// The most seconds counted between two hearings of a session, so a wake the machine slept
/// through is not counted as watched.
const LONGEST_GAP: u64 = 60;

/// One wake: each session playing now heard and folded into the day it started on, the
/// play recorded last proved against what the server said of it, members' plays let go of
/// while their history is off, and every day older than the days kept forgotten.
///
/// # Errors
///
/// Where the record cannot be read or written.
pub(super) async fn woke(ctx: &Ctx, server: &dyn serve::Fills) -> Result<(), Box<Problem>> {
    let now = ctx.stamp();
    let named = crate::settings::member_history(ctx);
    let mut recorder = record::recorder(ctx)?;
    recorder.listening_since.get_or_insert(now);
    match server.sessions().await {
        Err(_) => recorder.unanswered = true,
        Ok(sessions) => {
            recorder.unanswered = false;
            heard(ctx, &mut recorder, &sessions, now, named)?;
            if !sessions.is_empty() {
                super::proving::kept(ctx, super::proving::held(ctx, &recorder, &sessions))?;
            }
        }
    }
    record::keep_recorder(ctx, &recorder)?;
    if !named {
        unnamed(ctx)?;
    }
    forget_older(ctx);
    Ok(())
}

/// A wake at which the media server could not be asked at all.
///
/// # Errors
///
/// Where the record cannot be read or written.
pub(super) fn unheard(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let mut recorder = record::recorder(ctx)?;
    recorder.listening_since.get_or_insert(ctx.stamp());
    recorder.unanswered = true;
    record::keep_recorder(ctx, &recorder)
}

/// Fold `sessions` into the record: each into the day its play is already filed under, today
/// or yesterday, or into today as a new play.
fn heard(
    ctx: &Ctx,
    recorder: &mut Recorder,
    sessions: &[Streaming],
    now: Instant,
    named: bool,
) -> Result<(), Box<Problem>> {
    if sessions.is_empty() {
        return Ok(());
    }
    recorder.last_heard = Some(now);
    let today = ctx.today();
    let yesterday = now.earlier(DAY).day().unwrap_or(today);
    let mut days = [
        (yesterday, record::day(ctx, yesterday)?),
        (today, record::day(ctx, today)?),
    ];
    for session in sessions {
        let [(_, earlier), (_, later)] = &mut days;
        let day = if earlier.plays.contains_key(&session.session) {
            earlier
        } else {
            later
        };
        folded(day, session, now, named);
        let started = day
            .plays
            .get(&session.session)
            .map_or(now, |play| play.started);
        recorder.recorded = Some(record::recorded_of(session, started));
    }
    for (on, day) in &days {
        if !day.plays.is_empty() {
            record::keep_day(ctx, *on, day)?;
        }
    }
    Ok(())
}

/// Fold one session heard at `now` into `day`: a new play counted once, and an old one counted
/// the seconds since it was last heard, no more than [`LONGEST_GAP`] and none past the first
/// [`PAUSE_COUNTED`] of a pause.
pub(super) fn folded(day: &mut Day, session: &Streaming, now: Instant, named: bool) {
    let new = !day.plays.contains_key(&session.session);
    let play = day
        .plays
        .entry(session.session.clone())
        .or_insert_with(|| Play {
            started: now,
            heard: now,
            ..Play::default()
        });
    let counted = if new {
        0
    } else {
        counted(play, session.paused, now)
    };
    play.seconds += counted;
    play.heard = now;
    play.paused_since = session.paused.then(|| play.paused_since.unwrap_or(now));
    play.furthest = play.furthest.max(session.position);
    play.runtime = session.runtime.or(play.runtime);
    if named {
        play.account = Some(session.account.clone());
        play.item = Some(session.item.clone());
    }
    day.totals.plays += u64::from(new);
    day.totals.seconds += counted;
}

/// The seconds `play` is counted for since it was last heard, heard now `paused` or not.
fn counted(play: &Play, paused: bool, now: Instant) -> u64 {
    let gap = now.since(play.heard).min(LONGEST_GAP);
    if !paused {
        return gap;
    }
    let paused_before = play.paused_since.map_or(0, |since| play.heard.since(since));
    gap.min(PAUSE_COUNTED.saturating_sub(paused_before))
}

/// One page of the backfill, where it has not reached the newest play before the recorder
/// listened, answering whether another page is wanted.
///
/// # Errors
///
/// Where the record cannot be read or written.
pub(super) async fn paged(ctx: &Ctx, server: &dyn serve::Fills) -> Result<bool, Box<Problem>> {
    let mut recorder = record::recorder(ctx)?;
    if record::asked(ctx) {
        recorder.done = false;
        record::keep_asked(ctx, false)?;
    }
    let Some(listening) = recorder.listening_since else {
        return Ok(false);
    };
    if recorder.done {
        return Ok(false);
    }
    let kept_from = ctx
        .stamp()
        .earlier(u64::from(crate::settings::playback_keep_days(ctx)) * DAY);
    let since = recorder.reached.unwrap_or(Instant::EPOCH).max(kept_from);
    let Ok(answered) = server.played(since, PAGE).await else {
        return Ok(false);
    };
    let Some(plays) = answered else {
        recorder.reporting = PlaybackReporting::NotKept;
        recorder.done = true;
        record::keep_recorder(ctx, &recorder)?;
        return Ok(false);
    };
    recorder.reporting = PlaybackReporting::Kept;
    let before: Vec<&Played> = plays
        .iter()
        .filter(|play| play.started < listening)
        .collect();
    backfilled(ctx, &before, crate::settings::member_history(ctx))?;
    let full = plays.len() >= PAGE as usize;
    recorder.done = !full || before.len() < plays.len();
    if let Some(newest) = before.last().map(|play| play.started) {
        recorder.reached = Some(if full && newest == since {
            newest.later(1)
        } else {
            newest
        });
    }
    record::keep_recorder(ctx, &recorder)?;
    Ok(!recorder.done)
}

/// File each play the server reported under the day it started on, once.
fn backfilled(ctx: &Ctx, plays: &[&Played], named: bool) -> Result<(), Box<Problem>> {
    let mut days: BTreeMap<Date, Day> = BTreeMap::new();
    for played in plays {
        let Some(on) = played.started.day() else {
            continue;
        };
        let day = match days.entry(on) {
            Entry::Occupied(held) => held.into_mut(),
            Entry::Vacant(unread) => unread.insert(record::day(ctx, on)?),
        };
        reported(day, played, named);
    }
    for (on, day) in &days {
        record::keep_day(ctx, *on, day)?;
    }
    Ok(())
}

/// Fold one play the server reported into `day`, where it is not held already.
pub(super) fn reported(day: &mut Day, played: &Played, named: bool) {
    let key = format!("reported:{}:{}", played.started.seconds(), played.item.id);
    if day.plays.contains_key(&key) {
        return;
    }
    let seconds = played.position.unwrap_or_default();
    let play = Play {
        started: played.started,
        heard: played.started,
        furthest: played.position,
        runtime: played.runtime,
        seconds,
        ..Play::default()
    };
    let play = if named {
        Play {
            account: Some(played.account.clone()),
            item: Some(played.item.clone()),
            ..play
        }
    } else {
        play
    };
    day.plays.insert(key, play);
    day.totals.plays += 1;
    day.totals.seconds += seconds;
}

/// Let go of every play kept under a member, keeping each day's totals.
///
/// # Errors
///
/// Where a day cannot be read or written.
pub(super) fn unnamed(ctx: &Ctx) -> Result<(), Box<Problem>> {
    for on in record::days(ctx) {
        let day = record::day(ctx, on)?;
        if day.plays.values().any(Play::is_members) {
            let plays = day
                .plays
                .into_iter()
                .map(|(key, play)| (key, play.unnamed()))
                .collect();
            record::keep_day(ctx, on, &Day { plays, ..day })?;
        }
    }
    Ok(())
}

/// Forget every day older than the days kept.
fn forget_older(ctx: &Ctx) {
    let today = ctx.today();
    let keep = i64::from(crate::settings::playback_keep_days(ctx));
    for on in record::days(ctx) {
        if on.days_until(today) >= keep {
            record::forget_day(ctx, on);
        }
    }
}
