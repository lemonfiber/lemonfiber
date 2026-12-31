//! What was played while nobody listened, taken from the media server's playback reporting a
//! page at a time, oldest stretch first.

use std::collections::BTreeMap;
use std::time::Duration;

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_manifest::Date;

use super::listening::Unheard;
use super::placing::{placed, Placed};
use super::record::{self, Day, Play, Recorder};
use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::{DAY, HOUR};
use crate::model::PlaybackReporting;
use crate::ports::service::Played;

/// How long the recorder pauses between two pages of a backfill.
pub(super) const PAGE_PAUSE: Duration = Duration::from_secs(5);

/// How many plays one page of a backfill asks for.
pub(super) const PAGE: u32 = 200;

/// One page of the backfill, where a stretch nobody listened in is not filled yet, answering
/// whether another page is wanted.
///
/// # Errors
///
/// Where the record cannot be read or written.
pub(super) async fn paged(ctx: &Ctx, server: &dyn serve::Fills) -> Result<bool, Box<Problem>> {
    let recorder = record::recorder(ctx)?;
    let asked = record::asked(ctx);
    let stretch = recorder.unheard.front().copied();
    let Some(stretch) = stretch.filter(|_| asked || !recorder.done) else {
        return taken_up(ctx, asked);
    };
    let kept_from = ctx
        .stamp()
        .earlier(u64::from(crate::settings::playback_keep_days(ctx)) * DAY);
    let since = stretch.from.max(kept_from);
    let Ok(answered) = server.played(since, PAGE).await else {
        return Ok(false);
    };
    let items = answered.iter().flatten().map(|play| &play.item).collect();
    let placed = placed(server, items).await;
    let _held = record::held(ctx)?;
    taken_up(ctx, asked)?;
    let mut recorder = record::recorder(ctx)?;
    if recorder.unheard.front() != Some(&stretch) {
        return Ok(true);
    }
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
        .filter(|play| since <= play.started && play.started < stretch.until)
        .collect();
    backfilled(ctx, &mut recorder, (&taken, stretch), &placed)?;
    let last = taken.last().map(|play| play.started);
    recorder.reached = recorder.reached.max(last);
    if !full || taken.len() < before.len() {
        recorder.unheard.pop_front();
    } else if let (Some(filling), Some(last)) = (recorder.unheard.front_mut(), last) {
        filling.from = last.later(1);
    }
    recorder.done = recorder.unheard.is_empty();
    record::keep_recorder(ctx, &recorder)?;
    if recorder.done {
        unmarked(ctx)?;
    }
    Ok(!recorder.done)
}

/// Take a backfill `asked` for as taken up: another page is not wanted for it alone.
fn taken_up(ctx: &Ctx, asked: bool) -> Result<bool, Box<Problem>> {
    if asked {
        record::keep_asked(ctx, false)?;
    }
    Ok(false)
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

/// Count each play the server reported of `stretch` into the day it started on, once: under
/// its member where that member and the history kept of them are not gone since, and not at
/// all where the recorder heard it go on when it listened again.
fn backfilled(
    ctx: &Ctx,
    recorder: &mut Recorder,
    (plays, stretch): (&[&Played], Unheard),
    placed: &Placed,
) -> Result<(), Box<Problem>> {
    let history = crate::settings::member_history(ctx);
    let heard = heard_again(ctx, stretch);
    let mut by_day: BTreeMap<Date, Vec<&Played>> = BTreeMap::new();
    for played in plays {
        let again = heard.iter().any(|play| goes_on(played, play));
        if let Some(on) = played.started.day().filter(|_| !again) {
            by_day.entry(on).or_default().push(played);
        }
    }
    for (on, plays) in by_day {
        let mut day = record::day_or_aside(ctx, recorder, on)?;
        let named = |play: &Played| history && recorder.names(&play.account, play.started);
        reported(&mut day, &plays, &named, placed);
        record::keep_day(ctx, on, &day)?;
        recorder.heard_on(on, day.last_heard());
    }
    Ok(())
}

/// Each play first heard as `stretch` ended.
fn heard_again(ctx: &Ctx, stretch: Unheard) -> Vec<Play> {
    let day = stretch.until.day().map(|on| record::day(ctx, on));
    let plays = day.and_then(Result::ok).unwrap_or_default().plays;
    plays
        .into_values()
        .filter(|play| play.started == stretch.until)
        .collect()
}

/// Whether `reported` is `heard`, a play that was going on when the recorder listened again.
fn goes_on(reported: &Played, heard: &Play) -> bool {
    let lasts = reported.runtime.unwrap_or_default() + HOUR;
    reported.account == heard.account
        && reported.item.id == heard.item.id
        && heard.started.since(reported.started) <= lasts
}

/// Count each of `plays`, which the server reported and which started on `day`, into it, but
/// those counted already by a page whose end was not kept; under its member where `named` says
/// so, of the title `placed` says it is.
pub(super) fn reported(
    day: &mut Day,
    plays: &[&Played],
    named: &dyn Fn(&Played) -> bool,
    placed: &Placed,
) {
    let before = day.reported;
    for played in plays.iter().filter(|one| Some(one.started) > before) {
        let seconds = played.seconds.or(played.position).unwrap_or_default();
        if named(played) {
            day.keep(Play {
                started: played.started,
                heard: played.started,
                account: played.account.clone(),
                item: played.item.clone(),
                reference: placed.get(&played.item.id).copied(),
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

/// Let go of how far each day's plays were counted, once the backfill is done; one that cannot
/// be read is left as it is.
fn unmarked(ctx: &Ctx) -> Result<(), Box<Problem>> {
    for on in record::days(ctx)? {
        let marked = record::day(ctx, on)
            .ok()
            .filter(|day| day.reported.is_some());
        if let Some(mut day) = marked {
            day.reported = None;
            record::keep_day(ctx, on, &day)?;
        }
    }
    Ok(())
}
