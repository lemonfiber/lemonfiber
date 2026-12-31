//! What the recorder does at each wake: a deletion cut off finished, the sessions playing now
//! folded into the record, and whatever is older than the days kept let go.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_manifest::Date;

use super::placing::{placed, Placed};
use super::record::{self, Day, Play, Recorded, Recorder, Running, Said};
use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::{Instant, DAY};
use crate::ports::service::Streaming;

/// How long the recorder sleeps between wakes.
pub(crate) const WAKE: Duration = Duration::from_secs(30);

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
    let playing = answered.iter().flatten().map(|one| &one.item).collect();
    let placed = placed(server, playing).await;
    let _held = record::held(ctx)?;
    super::forgetting::finished(ctx)?;
    let named = crate::settings::member_history(ctx);
    let mut recorder = begun(ctx, now, answered.is_ok())?;
    if let Ok(sessions) = answered {
        let wake = Wake {
            now,
            named,
            placed: &placed,
        };
        heard(ctx, &mut recorder, &sessions, &wake)?;
        if !sessions.is_empty() || super::proving::aged(ctx, now) {
            super::proving::kept(ctx, super::proving::held(ctx, &recorder, &sessions))?;
        }
    }
    if !named {
        recorder.unname();
    }
    forget_older(ctx, &mut recorder)?;
    record::keep_recorder(ctx, &recorder)
}

/// The recorder at a wake at `now`, whether the media server `answered` it, each day whose
/// file is gone since the last noted as not known.
fn begun(ctx: &Ctx, now: Instant, answered: bool) -> Result<Recorder, Box<Problem>> {
    let mut recorder = record::recorder(ctx)?;
    let keep = u64::from(crate::settings::playback_keep_days(ctx)) * DAY;
    recorder.woken(now, answered, keep);
    let there = record::days(ctx)?;
    if let Some(heard) = recorder.gone(&there) {
        recorder.doubted(heard);
    }
    for on in there {
        if recorder.last_heard_on(on).is_none() {
            let heard = record::day(ctx, on).map_or(Some(now), |day| day.last_heard());
            recorder.heard_on(on, heard);
        }
    }
    Ok(recorder)
}

/// One wake, as the sessions heard at it are folded into the record.
struct Wake<'a> {
    /// When it is.
    now: Instant,
    /// Whether members' history is on.
    named: bool,
    /// What each title playing is, as the media server places it.
    placed: &'a Placed,
}

/// A wake at which the media server could not be asked at all.
///
/// # Errors
///
/// Where the record cannot be read or written.
pub(super) fn unheard(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let _held = record::held(ctx)?;
    super::forgetting::finished(ctx)?;
    record::keep_recorder(ctx, &begun(ctx, ctx.stamp(), false)?)
}

/// Each day read so far, by its date.
type Days = BTreeMap<Date, Day>;

/// The day `on`, read once: one that cannot be read is put aside, what was played on it noted
/// as not known, and a new one begun.
fn read<'d>(
    ctx: &Ctx,
    days: &'d mut Days,
    recorder: &mut Recorder,
    on: Date,
) -> Result<&'d mut Day, Box<Problem>> {
    Ok(match days.entry(on) {
        Entry::Occupied(read) => read.into_mut(),
        Entry::Vacant(unread) => unread.insert(record::day_or_aside(ctx, recorder, on)?),
    })
}

/// Fold `sessions` into the record, each into the day its play is counted into already, or
/// into today as a new play, and let go of each session that is gone.
fn heard(
    ctx: &Ctx,
    recorder: &mut Recorder,
    sessions: &[Streaming],
    wake: &Wake<'_>,
) -> Result<(), Box<Problem>> {
    let now = wake.now;
    recorder.running.retain(|id, running| {
        let deleted = wake.named && running.row.is_none() && now.since(running.heard) <= GOES_ON;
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
        let running = going_on(ctx, &mut days, recorder, (session, sessions), wake)?;
        let on = running.as_ref().and_then(|one| one.counted.day());
        let on = on.unwrap_or(today);
        into.insert(on);
        let kept = running.as_ref().is_some_and(|one| one.row.is_some());
        let named = wake.named && (kept || recorder.names(&session.account, now));
        let day = read(ctx, &mut days, recorder, on)?;
        let running = folded(day, running, session, now, named);
        if let Some(play) = running.row.as_ref().and_then(|row| day.plays.get_mut(row)) {
            let reference = wake.placed.get(&session.item.id).copied();
            play.reference = play.reference.or(reference);
        }
        recorder.recorded = Some(recorded_of(session, &running));
        recorder.running.insert(session.session.clone(), running);
    }
    days.retain(|on, _| into.contains(on));
    for (on, day) in &days {
        record::keep_day(ctx, *on, day)?;
        recorder.heard_on(*on, day.last_heard());
    }
    Ok(())
}

/// The play `session` of `sessions`, heard at `wake`, goes on with, or none where it is a new
/// one: the one its session was last heard playing; where no session plays it any more, one
/// kept under nobody that runs as long; or one of the same member and title that no session
/// plays and that was heard until a moment ago.
fn going_on(
    ctx: &Ctx,
    days: &mut Days,
    recorder: &mut Recorder,
    (session, sessions): (&Streaming, &[Streaming]),
    wake: &Wake<'_>,
) -> Result<Option<Running>, Box<Problem>> {
    let today = ctx.today();
    let now = wake.now;
    if let Some(running) = recorder.running.get(&session.session).cloned() {
        let Some(row) = &running.row else {
            return Ok(running.may_be(session).then(|| running.clone()));
        };
        let on = running.counted.day().unwrap_or(today);
        let kept = read(ctx, days, recorder, on)?.plays.get(row);
        if kept.is_none_or(|play| plays(play, session)) {
            return Ok(Some(running));
        }
    }
    if !wake.named {
        return Ok(None);
    }
    let playing = |id: &str| sessions.iter().any(|one| one.session == id);
    let unnamed = recorder.running.iter().find(|(id, one)| {
        one.row.is_none() && !playing(id) && one.runtime.is_some() && one.may_be(session)
    });
    if let Some((_, running)) = unnamed {
        return Ok(Some(running.clone()));
    }
    for started in [now, now.earlier(DAY)] {
        let counted = record::day_of(started);
        let on = counted.day().unwrap_or(today);
        let running: Vec<Running> = recorder.running.values().cloned().collect();
        let taken = |row: &String| {
            let mut running = running.iter();
            running.any(|one| one.counted == counted && one.row.as_ref() == Some(row))
        };
        let day = read(ctx, days, recorder, on)?;
        let left = day.plays.iter().find(|(row, play)| {
            plays(play, session) && now.since(play.heard) <= GOES_ON && !taken(row)
        });
        if let Some((row, play)) = left {
            return Ok(Some(Running {
                counted,
                heard: play.heard,
                paused_since: None,
                runtime: play.runtime,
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
        runtime: None,
        row: named.then(|| {
            day.keep(Play {
                started: now,
                heard: now,
                account: session.account.clone(),
                item: session.item.clone(),
                reference: None,
                furthest: None,
                runtime: None,
                seconds: 0,
            })
        }),
    });
    let counted = counted(&running, session.paused, now);
    running.heard = now;
    running.runtime = session.runtime.or(running.runtime);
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

/// Forget every day older than the days kept, and what a write cut off left beside the days;
/// no day while the clock jumped ahead less than a day ago.
fn forget_older(ctx: &Ctx, recorder: &mut Recorder) -> Result<(), Box<Problem>> {
    let today = ctx.today();
    let keep = i64::from(crate::settings::playback_keep_days(ctx));
    let jumped = recorder.jumped.is_some();
    let old = |on: Date| !jumped && on.days_until(today) >= keep;
    record::tidied(ctx, &old);
    for on in record::days(ctx)?.into_iter().filter(|on| old(*on)) {
        record::forget_day(ctx, on);
    }
    recorder.gone(&record::days(ctx)?);
    Ok(())
}
