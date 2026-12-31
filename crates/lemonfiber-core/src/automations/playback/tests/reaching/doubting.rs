//! What the recorder notes as not known: a stretch it did not listen in, a day whose file is
//! gone or cannot be read, and a clock that jumped.

use super::naming::{heard_at, machine_reporting};
use super::*;
use crate::instant::{Instant, HOUR};

/// What the recorder keeps of itself on `ctx`'s machine.
fn kept(ctx: &Ctx) -> record::Recorder {
    record::recorder(ctx).unwrap_or_default()
}

#[tokio::test]
async fn a_stretch_nobody_listened_in_is_noted_and_filled_from_what_the_server_reports() {
    let (_project, mut ctx) = machine_reporting("playback-stretch");
    let playing = session(300, false);
    heard_at(&mut ctx, 0, &[]).await;
    let first = ctx.stamp();
    let server = served(&ctx).await;
    assert_eq!(paged(&ctx, server.as_ref()).await.ok(), Some(false));
    assert!(kept(&ctx).done && kept(&ctx).unheard.is_empty());

    heard_at(&mut ctx, 60, &[]).await;
    assert!(kept(&ctx).unheard.is_empty(), "a wake a minute later");
    heard_at(&mut ctx, 60 + 3 * HOUR, std::slice::from_ref(&playing)).await;
    let again = ctx.stamp();
    let stretch = Unheard {
        from: first.later(61),
        until: again,
    };
    assert_eq!(kept(&ctx).unheard, [stretch]);
    assert!(!kept(&ctx).done);

    let mut other = played(first.later(HOUR));
    other.item.id = "spring".to_owned();
    let reports = [
        played(first.later(30)),
        other,
        played(again.earlier(600)),
        played(again.later(5)),
    ];
    let ctx = ctx.with_http(reporting_plays(
        &serde_json::to_value(reports).unwrap_or_default(),
    ));
    let server = served(&ctx).await;
    assert_eq!(paged(&ctx, server.as_ref()).await.ok(), Some(false));

    assert!(kept(&ctx).done && kept(&ctx).unheard.is_empty());
    let plays: Vec<_> = record::days(&ctx)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|on| record::day(&ctx, on).ok())
        .flat_map(|day| day.plays.into_values())
        .map(|play| (play.item.id, play.started))
        .collect();
    assert_eq!(plays.len(), 2, "{plays:?}");
    assert!(plays.contains(&("spring".to_owned(), first.later(HOUR))));
    assert!(plays.contains(&(playing.item.id, again)), "going on, once");
}

#[tokio::test]
async fn a_day_whose_file_is_gone_leaves_when_it_was_last_heard_as_not_known() {
    let (_project, mut ctx) = machine_reporting("playback-day-gone");
    heard_at(&mut ctx, 0, &[session(300, false)]).await;
    let heard = ctx.stamp();
    let day = ctx.today();
    assert_eq!(kept(&ctx).unsure, None);
    record::forget_day(&ctx, day);
    heard_at(&mut ctx, 30, &[]).await;
    assert_eq!(kept(&ctx).unsure, Some(heard));
    assert!(kept(&ctx).heard.is_empty());
}

/// A day the recorder needs and cannot read is put aside, and it goes on recording; a deletion
/// takes what was put aside.
#[tokio::test]
async fn a_day_that_cannot_be_read_is_put_aside_and_the_recorder_goes_on() {
    let (_project, mut ctx) = machine_reporting("playback-day-aside");
    let days = record::at(&ctx).unwrap_or_default().join("days");
    let file = days.join(format!("{}.json", ctx.today()));
    assert!(std::fs::create_dir_all(&days).is_ok());
    assert!(std::fs::write(&file, "not a day, but Sintel").is_ok());

    heard_at(&mut ctx, 0, &[session(300, false)]).await;

    assert_eq!(kept(&ctx).unsure, Some(ctx.stamp()));
    let day = record::day(&ctx, ctx.today()).unwrap_or_default();
    assert_eq!(day.plays.len(), 1);
    let aside = days.join(format!("{}.json.unread", ctx.today()));
    assert!(aside.exists());
    assert!(super::super::super::forgetting::forgotten(&ctx, true).is_ok());
    assert!(!aside.exists());
}

#[tokio::test]
async fn a_clock_that_jumped_ahead_deletes_no_day_until_a_day_has_passed_and_back_is_not_known() {
    let (_project, mut ctx) = machine_reporting("playback-clock");
    heard_at(&mut ctx, 0, &[session(300, false)]).await;
    let recorded = ctx.today();
    let there = |ctx: &Ctx| record::days(ctx).unwrap_or_default().contains(&recorded);
    let year = 2 * u64::from(crate::settings::playback_keep_days(&ctx)) * DAY;

    heard_at(&mut ctx, year, &[]).await;
    heard_at(&mut ctx, year + 30, &[]).await;
    assert!(there(&ctx) && kept(&ctx).jumped.is_some());

    heard_at(&mut ctx, 60, &[]).await;
    assert!(there(&ctx) && kept(&ctx).jumped.is_none());
    assert_eq!(kept(&ctx).unsure, Some(ctx.stamp()));
    assert!(kept(&ctx)
        .unheard
        .iter()
        .all(|one| one.until <= ctx.stamp()));

    heard_at(&mut ctx, year, &[]).await;
    heard_at(&mut ctx, year + DAY, &[]).await;
    assert!(!there(&ctx), "a clock that stays ahead is the time");
}

#[tokio::test]
async fn the_record_is_proved_again_each_day_though_nothing_plays() {
    let (_project, mut ctx) = machine_reporting("playback-proved-daily");
    heard_at(&mut ctx, 0, &[session(300, false)]).await;
    let checked = |ctx: &Ctx| record::proved(ctx).map(|proved| proved.checked);
    let first = checked(&ctx);
    heard_at(&mut ctx, HOUR, &[]).await;
    assert_eq!(checked(&ctx), first);
    heard_at(&mut ctx, DAY, &[]).await;
    assert_eq!(checked(&ctx), Some(ctx.stamp().seconds()));
}

/// The file put aside for a day goes with the days as old as it.
#[tokio::test]
async fn what_a_write_cut_off_left_goes_at_the_next_wake_and_an_old_day_put_aside_with_it() {
    let (_project, mut ctx) = machine_reporting("playback-strays");
    let days = record::at(&ctx).unwrap_or_default().join("days");
    assert!(std::fs::create_dir_all(&days).is_ok());
    let today = ctx.today();
    let keep = 1 + u64::from(crate::settings::playback_keep_days(&ctx));
    let old = Instant::earlier(ctx.stamp(), keep * DAY).day();
    let old = old.unwrap_or(today);
    for name in [
        format!("{today}.json.writing"),
        format!("{old}.json.unread"),
        format!("{today}.json.unread"),
    ] {
        assert!(std::fs::write(days.join(name), "Sintel").is_ok());
    }
    heard_at(&mut ctx, 0, &[]).await;
    let left: Vec<_> = std::fs::read_dir(&days)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left, [format!("{today}.json.unread")]);
}

/// A stretch let go of while the media server says what was played in it: the page counts
/// nothing, and what is asked for by then is asked next.
#[tokio::test]
async fn a_page_of_a_stretch_that_is_gone_meanwhile_counts_nothing() {
    let (_project, ctx) = machine_reporting("playback-stretch-gone");
    listening(&ctx, false);
    let since = lemonfiber_fixtures::ports::moment(0);
    let page = serde_json::to_value(vec![played(since.earlier(HOUR))]).unwrap_or_default();
    let inner = Fake::by_path(vec![ready(), (media::serve("played"), answered(&page))]);
    let deciding = ctx.clone();
    let asked = ctx.clone().with_http(Fake::handing(move |request| {
        let (inner, ctx) = (Arc::clone(&inner), deciding.clone());
        Box::pin(async move {
            if request.url.ends_with(media::serve("played")) {
                let mut gone = kept(&ctx);
                gone.unheard.clear();
                assert!(record::keep_recorder(&ctx, &gone).is_ok());
            }
            crate::ports::Http::send(inner.as_ref(), &request).await
        })
    }));
    let server = served(&asked).await;

    assert_eq!(paged(&asked, server.as_ref()).await.ok(), Some(true));

    let days = record::days(&ctx).unwrap_or_default();
    assert!(days.is_empty(), "{days:?}");
}
