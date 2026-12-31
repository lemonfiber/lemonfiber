//! A deletion of the history is for good: what is written after it names nothing from before
//! it, and one that was cut off is finished.

use super::naming::{heard_at, machine_reporting};
use super::*;
use crate::instant::HOUR;

/// Delete the history kept on `ctx`'s machine.
fn forget(ctx: &Ctx) -> Result<HistoryForgetting, Box<crate::error::Problem>> {
    super::super::super::forgetting::forgotten(ctx, true)
}

/// Every play kept under a member on `ctx`'s machine.
fn named(ctx: &Ctx) -> Vec<record::Play> {
    record::days(ctx)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|on| record::day(ctx, on).ok())
        .flat_map(|day| day.plays.into_values())
        .collect()
}

/// A media server reporting one play of yesterday, and nothing playing.
fn reporting_yesterday() -> Arc<Fake> {
    let play = played(lemonfiber_fixtures::ports::moment(0).earlier(DAY));
    reporting_plays(&serde_json::to_value(vec![play]).unwrap_or_default())
}

/// A page of the backfill that was under way, and one taken later, count what was played
/// before the deletion and name none of it.
#[tokio::test]
async fn no_page_of_a_backfill_brings_back_what_was_deleted() {
    for (name, under_way) in [
        ("playback-forgot-page", true),
        ("playback-forgot-later", false),
    ] {
        let (_project, ctx) = reporting(name, reporting_yesterday());
        listening(&ctx, false);
        let ctx = if under_way {
            let deleting = ctx.clone();
            let inner = reporting_yesterday();
            ctx.with_http(Fake::handing(move |request| {
                let (inner, deleting) = (Arc::clone(&inner), deleting.clone());
                Box::pin(async move {
                    if request.url.ends_with(media::serve("played")) {
                        assert!(forget(&deleting).is_ok());
                    }
                    crate::ports::Http::send(inner.as_ref(), &request).await
                })
            }))
        } else {
            assert!(forget(&ctx).is_ok());
            ctx
        };
        let server = served(&ctx).await;
        assert_eq!(paged(&ctx, server.as_ref()).await.ok(), Some(false));

        assert!(named(&ctx).is_empty(), "{name}");
        let kept = everything(&ctx);
        assert!(!kept.contains("sintel"), "{name}: {kept}");
        let counted: u64 = record::days(&ctx)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|on| record::day(&ctx, on).ok())
            .map(|day| day.totals.plays)
            .sum();
        assert_eq!(counted, 1, "{name}");
    }
}

/// Killed after it began, a deletion is finished at the next wake: what is from before it goes,
/// what was played since stays.
#[tokio::test]
async fn a_deletion_cut_off_is_finished_at_the_next_wake() {
    let (_project, mut ctx) = machine_reporting("playback-forgot-midway");
    heard_at(&mut ctx, 0, &[session(300, false)]).await;
    let mut recorder = record::recorder(&ctx).unwrap_or_default();
    recorder.deleted = Some(ctx.stamp());
    recorder.forgetting = true;
    assert!(record::keep_recorder(&ctx, &recorder).is_ok());
    let since = ctx.stamp().later(10);
    let mut day = record::day(&ctx, ctx.today()).unwrap_or_default();
    let before = named(&ctx);
    let later = before.first().cloned().map(|play| record::Play {
        started: since,
        heard: since,
        ..play
    });
    day.keep(later.unwrap_or_else(|| unreachable!("a play is kept")));
    assert!(record::keep_day(&ctx, ctx.today(), &day).is_ok());
    let shown = asked(&ctx, PlaybackStatsAction::Show).await;
    assert_eq!(
        shown.map(|shown| (shown.deletion, shown.deleted)),
        Some((
            Some(crate::model::HistoryDeletion::CutOff),
            Some(ctx.stamp())
        ))
    );

    heard_at(&mut ctx, 60, &[]).await;

    let left: Vec<_> = named(&ctx).into_iter().map(|play| play.started).collect();
    assert_eq!(left, [since]);
    assert!(!record::recorder(&ctx).unwrap_or_default().forgetting);
}

/// What cleanup and the recorder keep of themselves never keeps the plays: either is dropped
/// where it cannot be read.
#[tokio::test]
async fn a_list_that_cannot_be_read_keeps_no_play_from_being_deleted() {
    let (_project, mut ctx) = machine_reporting("playback-forgot-unread");
    let layout = crate::app::targets::layout(&ctx);
    let plans = layout.map(|paths| paths.cleanup().join("plans.json"));
    let plans = plans.unwrap_or_default();
    assert!(std::fs::create_dir_all(plans.parent().unwrap_or(&plans)).is_ok());
    let recorder = record::at(&ctx).unwrap_or_default().join(RECORDER);
    for broken in [&plans, &recorder] {
        heard_at(&mut ctx, 0, &[session(300, false)]).await;
        assert!(std::fs::write(broken, "Sintel, and no list").is_ok());
        let deleted = forget(&ctx);
        assert_eq!(deleted.map(|one| one.plays).ok(), Some(1), "{broken:?}");
        assert!(named(&ctx).is_empty(), "{broken:?}");
        let kept = std::fs::read_to_string(broken).unwrap_or_default();
        assert!(!kept.contains("Sintel"), "{kept}");
        assert!(std::fs::remove_file(&recorder).is_ok());
    }
}

/// What a write cut off left beside the days, or cannot be read and was put aside, goes; one
/// that cannot be removed is named.
#[tokio::test]
async fn a_file_beside_the_days_goes_with_them_or_is_named() {
    let (_project, ctx) = super::super::recorded("playback-forgot-strays");
    let days = record::at(&ctx).unwrap_or_default().join("days");
    let stray = days.join("2026-01-01.json.writing");
    let shut = days.join("2026-01-02.json.unread");
    assert!(std::fs::write(&stray, "Sintel").is_ok());
    assert!(std::fs::create_dir_all(shut.join("inside")).is_ok());

    let refused = forget(&ctx).err();

    assert!(!stray.exists());
    assert!(refused.is_some_and(|problem| {
        problem.code == crate::error::codes::automation::HISTORY_LEFT
            && problem.summary.contains("2026-01-02.json.unread")
    }));
    assert!(named(&ctx).is_empty());
    assert!(!record::recorder(&ctx).unwrap_or_default().forgetting);
    assert!(std::fs::remove_dir_all(&shut).is_ok());
    assert!(forget(&ctx).is_ok());
}

/// Taken out of the household, a member is taken out of every play, and none of theirs from
/// before then is kept under them again; everybody else's stay.
#[tokio::test]
async fn a_member_taken_out_is_taken_out_of_every_play_and_stays_out() {
    let (_project, mut ctx) = machine_reporting("playback-left");
    let mut other = session(300, false);
    other.session = "ps2".to_owned();
    other.account = "b8".to_owned();
    heard_at(&mut ctx, 0, &[session(300, false), other]).await;
    assert!(super::super::hidden(&ctx, ACCOUNT, true).is_ok());
    let quiet = ctx.stamp().earlier(2 * DAY).day();
    let quiet = quiet.unwrap_or_else(|| ctx.today());
    assert!(record::keep_day(&ctx, quiet, &record::Day::default()).is_ok());
    let totals = |ctx: &Ctx| record::day(ctx, ctx.today()).unwrap_or_default().totals;
    let before = totals(&ctx);

    let mut rehearsing = ctx.clone();
    rehearsing.dry_run = true;
    assert!(crate::automations::taken_out(&rehearsing, ACCOUNT).is_ok());
    assert_eq!(named(&ctx).len(), 2);
    assert!(crate::automations::taken_out(&ctx, ACCOUNT).is_ok());

    let accounts =
        |ctx: &Ctx| -> Vec<String> { named(ctx).into_iter().map(|play| play.account).collect() };
    assert_eq!(accounts(&ctx), ["b8"]);
    assert_eq!(totals(&ctx), before);
    let kept = everything(&ctx);
    assert!(!kept.contains(ACCOUNT), "{kept}");

    heard_at(&mut ctx, 0, &[session(330, false)]).await;
    assert_eq!(accounts(&ctx), ["b8"], "a wake under way");
    let mut again = session(30, false);
    again.session = "ps3".to_owned();
    heard_at(&mut ctx, HOUR, &[again]).await;
    assert!(
        accounts(&ctx).contains(&ACCOUNT.to_owned()),
        "invited again"
    );
}

/// A day that cannot be read may still name them, and that is said.
#[tokio::test]
async fn a_member_who_may_still_be_named_in_a_day_is_not_said_to_be_taken_out() {
    let (_project, ctx) = super::super::recorded("playback-left-unread");
    let days = record::at(&ctx).unwrap_or_default().join("days");
    assert!(std::fs::write(days.join("2026-01-01.json"), "not a day").is_ok());
    assert!(crate::automations::taken_out(&ctx, ACCOUNT).is_err());
    assert!(named(&ctx).is_empty(), "every other day is without them");
}

/// Kept under nobody, a session that goes on to something running otherwise is another play,
/// and one that comes back under another session is the same.
#[tokio::test]
async fn a_play_kept_under_nobody_is_told_from_the_next_by_how_long_it_runs() {
    let (_project, mut ctx) = machine_reporting("playback-nobody-next");
    heard_at(&mut ctx, 0, &[session(300, false)]).await;
    assert!(forget(&ctx).is_ok());
    let mut again = session(360, false);
    again.session = "ps2".to_owned();
    heard_at(&mut ctx, 60, std::slice::from_ref(&again)).await;
    let plays = |ctx: &Ctx| {
        record::day(ctx, ctx.today())
            .unwrap_or_default()
            .totals
            .plays
    };
    assert_eq!((plays(&ctx), named(&ctx).len()), (1, 0));

    let mut next = again;
    next.item.id = "spring".to_owned();
    next.runtime = Some(464);
    heard_at(&mut ctx, 90, &[next]).await;
    assert_eq!((plays(&ctx), named(&ctx).len()), (2, 1));
}
