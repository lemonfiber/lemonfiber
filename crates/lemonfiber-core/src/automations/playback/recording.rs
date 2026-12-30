//! What the recorder does at each wake: the sessions playing now folded into the record,
//! a page of the server's playback reporting taken where the backfill has not reached the
//! newest play, and whatever is older than the days kept let go.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_manifest::Date;

use super::record::{self, Day, Play, Recorded, Recorder, Running, Said};
use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::{Instant, DAY};
use crate::model::PlaybackReporting;
use crate::ports::service::{Played, Streaming};

/// How long the recorder sleeps between wakes.
pub(crate) const WAKE: Duration = Duration::from_secs(30);

/// How long it pauses between two pages of a backfill.
pub(super) const PAGE_PAUSE: Duration = Duration::from_secs(5);

/// How many plays one page of a backfill asks for.
pub(super) const PAGE: u32 = 200;

/// How many seconds a play may go unheard and still be the same one once it is heard again.
const GOES_ON: u64 = 300;

/// How many seconds of a pause count as watched.
const PAUSE_COUNTED: u64 = 600;

/// The most seconds counted between two hearings of a session, so a wake the machine slept
/// through is not counted as watched.
const LONGEST_GAP: u64 = 60;

/// One wake: each session playing now heard and folded into the day it is counted into, the
/// play recorded last proved against what the server said of it, nothing named to anybody
/// from here on while members' history is off, and every day older than the days kept
/// forgotten.
///
/// Whether members' history is on is read once the record is held, so nothing is kept under a
/// member after it was turned off, however long the media server took to answer.
///
/// # Errors
///
/// Where the record cannot be read or written.
pub(super) async fn woke(ctx: &Ctx, server: &dyn serve::Fills) -> Result<(), Box<Problem>> {
    let now = ctx.stamp();
    let answered = server.sessions().await;
    let _held = record::held(ctx)?;
    let named = crate::settings::member_history(ctx);
    let mut recorder = record::recorder(ctx)?;
    recorder.listening_since.get_or_insert(now);
    match answered {
        Err(_) => recorder.unanswered = true,
        Ok(sessions) => {
            recorder.unanswered = false;
            heard(ctx, &mut recorder, &sessions, now, named)?;
            if !sessions.is_empty() {
                super::proving::kept(ctx, super::proving::held(ctx, &recorder, &sessions))?;
            }
        }
    }
    if !named {
        recorder.unname();
    }
    record::keep_recorder(ctx, &recorder)?;
    forget_older(ctx)
}

/// A wake at which the media server could not be asked at all.
///
/// # Errors
///
/// Where the record cannot be read or written.
pub(super) fn unheard(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let _held = record::held(ctx)?;
    let mut recorder = record::recorder(ctx)?;
    recorder.listening_since.get_or_insert(ctx.stamp());
    recorder.unanswered = true;
    record::keep_recorder(ctx, &recorder)
}

/// Each day read so far, by its date.
type Days = BTreeMap<Date, Day>;

/// The day `on`, read once.
fn read<'d>(ctx: &Ctx, days: &'d mut Days, on: Date) -> Result<&'d mut Day, Box<Problem>> {
    Ok(match days.entry(on) {
        Entry::Occupied(read) => read.into_mut(),
        Entry::Vacant(unread) => unread.insert(record::day(ctx, on)?),
    })
}

/// Fold `sessions` into the record, each into the day its play is counted into already, or
/// into today as a new play, and let go of each session that is gone.
fn heard(
    ctx: &Ctx,
    recorder: &mut Recorder,
    sessions: &[Streaming],
    now: Instant,
    named: bool,
) -> Result<(), Box<Problem>> {
    recorder.running.retain(|id, running| {
        let deleted = named && running.row.is_none() && now.since(running.heard) <= GOES_ON;
        deleted || sessions.iter().any(|session| session.session == *id)
    });
    if sessions.is_empty() {
        return Ok(());
    }
    recorder.last_heard = Some(now);
    let today = ctx.today();
    let mut days = Days::new();
    let mut into = BTreeSet::new();
    for session in sessions {
        let running = going_on(ctx, &mut days, recorder, (session, now), named)?;
        let on = running.as_ref().and_then(|one| one.counted.day());
        let on = on.unwrap_or(today);
        into.insert(on);
        let day = read(ctx, &mut days, on)?;
        let running = folded(day, running, session, now, named);
        recorder.recorded = Some(recorded_of(session, &running));
        recorder.running.insert(session.session.clone(), running);
    }
    days.retain(|on, _| into.contains(on));
    for (on, day) in &days {
        record::keep_day(ctx, *on, day)?;
    }
    Ok(())
}

/// The play `session`, heard at `now`, goes on with, or none where it is a new one: the one
/// its session was last heard playing, or one of the same member and title that no session
/// plays and that was heard until a moment ago.
fn going_on(
    ctx: &Ctx,
    days: &mut Days,
    recorder: &Recorder,
    (session, now): (&Streaming, Instant),
    named: bool,
) -> Result<Option<Running>, Box<Problem>> {
    let today = ctx.today();
    if let Some(running) = recorder.running.get(&session.session) {
        let Some(row) = &running.row else {
            return Ok(Some(running.clone()));
        };
        let on = running.counted.day().unwrap_or(today);
        let kept = read(ctx, days, on)?.plays.get(row);
        if kept.is_none_or(|play| plays(play, session)) {
            return Ok(Some(running.clone()));
        }
    }
    if !named {
        return Ok(None);
    }
    for started in [now, now.earlier(DAY)] {
        let counted = record::day_of(started);
        let on = counted.day().unwrap_or(today);
        let taken = |row: &String| {
            let mut running = recorder.running.values();
            running.any(|one| one.counted == counted && one.row.as_ref() == Some(row))
        };
        let left = read(ctx, days, on)?.plays.iter().find(|(row, play)| {
            plays(play, session) && now.since(play.heard) <= GOES_ON && !taken(row)
        });
        if let Some((row, play)) = left {
            return Ok(Some(Running {
                counted,
                heard: play.heard,
                paused_since: None,
                row: Some(row.clone()),
            }));
        }
    }
    Ok(None)
}

/// Whether `session` plays what `play` was of, under the same member.
fn plays(play: &Play, session: &Streaming) -> bool {
    play.account == session.account && play.item.id == session.item.id
}

/// What is kept of the play `session` is of, recorded last and going on as `running`.
fn recorded_of(session: &Streaming, running: &Running) -> Recorded {
    Recorded {
        counted: running.counted,
        named: running.row.clone().map(|row| Said {
            session: session.session.clone(),
            row,
            account: session.account.clone(),
            item: session.item.id.clone(),
        }),
    }
}

/// Fold one session heard at `now`, going on as `running` or new, into `day`, the day it is
/// counted into: a new play counted once, and an old one counted the seconds since it was last
/// heard, no more than [`LONGEST_GAP`] and none past the first [`PAUSE_COUNTED`] of a pause.
/// Answers how it goes on.
///
/// A new play is kept under its member while members' history is `named`. One kept under nobody
/// stays so for as long as it plays, and one that was kept under its member is left as it is
/// from the first time it is heard with that off.
pub(super) fn folded(
    day: &mut Day,
    running: Option<Running>,
    session: &Streaming,
    now: Instant,
    named: bool,
) -> Running {
    let new = running.is_none();
    let mut running = running.unwrap_or_else(|| Running {
        counted: record::day_of(now),
        heard: now,
        paused_since: None,
        row: named.then(|| {
            day.keep(Play {
                started: now,
                heard: now,
                account: session.account.clone(),
                item: session.item.clone(),
                furthest: None,
                runtime: None,
                seconds: 0,
            })
        }),
    });
    let counted = counted(&running, session.paused, now);
    running.heard = now;
    running.paused_since = session.paused.then(|| running.paused_since.unwrap_or(now));
    running.row = running
        .row
        .filter(|row| named && day.plays.contains_key(row));
    match running.row.as_ref().and_then(|row| day.plays.get_mut(row)) {
        Some(play) => {
            play.heard = now;
            play.furthest = play.furthest.max(session.position);
            play.runtime = session.runtime.or(play.runtime);
            play.seconds += counted;
        }
        None => day.heard_unnamed(now),
    }
    day.totals.plays += u64::from(new);
    day.totals.seconds += counted;
    running
}

/// The seconds `play` is counted for since it was last heard, heard now `paused` or not.
fn counted(play: &Running, paused: bool, now: Instant) -> u64 {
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
    let recorder = record::recorder(ctx)?;
    let asked = record::asked(ctx);
    let Some(listening) = recorder.listening_since else {
        return Ok(false);
    };
    if recorder.done && !asked {
        return Ok(false);
    }
    let kept_from = ctx
        .stamp()
        .earlier(u64::from(crate::settings::playback_keep_days(ctx)) * DAY);
    let since = recorder
        .reached
        .map_or(Instant::EPOCH, |reached| reached.later(1))
        .max(kept_from);
    let Ok(answered) = server.played(since, PAGE).await else {
        return Ok(false);
    };
    let _held = record::held(ctx)?;
    if asked {
        record::keep_asked(ctx, false)?;
    }
    let mut recorder = record::recorder(ctx)?;
    let Some(plays) = answered else {
        recorder.reporting = PlaybackReporting::NotKept;
        recorder.done = true;
        record::keep_recorder(ctx, &recorder)?;
        return Ok(false);
    };
    recorder.reporting = PlaybackReporting::Kept;
    let full = plays.len() >= PAGE as usize;
    let before = whole(&plays, full);
    let taken: Vec<&Played> = before
        .iter()
        .copied()
        .filter(|play| since <= play.started && play.started < listening)
        .collect();
    backfilled(ctx, &taken, crate::settings::member_history(ctx))?;
    recorder.done = !full || taken.len() < before.len();
    recorder.reached = taken.last().map(|play| play.started).or(recorder.reached);
    record::keep_recorder(ctx, &recorder)?;
    if recorder.done {
        unmarked(ctx)?;
    }
    Ok(!recorder.done)
}

/// Each of `plays`, a page oldest first, that the next page answers none beside: where the
/// page is `full`, without those that started at its last second, unless every one did.
fn whole(plays: &[Played], full: bool) -> Vec<&Played> {
    let last = plays.last().map(|play| play.started);
    let earlier: Vec<&Played> = plays
        .iter()
        .filter(|play| Some(play.started) != last)
        .collect();
    if full && !earlier.is_empty() {
        earlier
    } else {
        plays.iter().collect()
    }
}

/// Count each play the server reported into the day it started on, once.
fn backfilled(ctx: &Ctx, plays: &[&Played], named: bool) -> Result<(), Box<Problem>> {
    let mut by_day: BTreeMap<Date, Vec<&Played>> = BTreeMap::new();
    for played in plays {
        if let Some(on) = played.started.day() {
            by_day.entry(on).or_default().push(played);
        }
    }
    for (on, plays) in by_day {
        let mut day = record::day(ctx, on)?;
        reported(&mut day, &plays, named);
        record::keep_day(ctx, on, &day)?;
    }
    Ok(())
}

/// Count each of `plays`, which the server reported and which started on `day`, into it, but
/// those counted already by a page whose end was not kept; under its member where members'
/// history is `named`.
pub(super) fn reported(day: &mut Day, plays: &[&Played], named: bool) {
    let before = day.reported;
    for played in plays.iter().filter(|one| Some(one.started) > before) {
        let seconds = played.position.unwrap_or_default();
        if named {
            day.keep(Play {
                started: played.started,
                heard: played.started,
                account: played.account.clone(),
                item: played.item.clone(),
                furthest: played.position,
                runtime: played.runtime,
                seconds,
            });
        } else {
            day.heard_unnamed(played.started);
        }
        day.totals.plays += 1;
        day.totals.seconds += seconds;
        day.reported = day.reported.max(Some(played.started));
    }
}

/// Let go of how far each day's plays were counted, once the backfill is done.
fn unmarked(ctx: &Ctx) -> Result<(), Box<Problem>> {
    for on in record::days(ctx)? {
        let mut day = record::day(ctx, on)?;
        if day.reported.take().is_some() {
            record::keep_day(ctx, on, &day)?;
        }
    }
    Ok(())
}

/// Forget every day older than the days kept.
fn forget_older(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let today = ctx.today();
    let keep = i64::from(crate::settings::playback_keep_days(ctx));
    for on in record::days(ctx)? {
        if on.days_until(today) >= keep {
            record::forget_day(ctx, on);
        }
    }
    Ok(())
}
