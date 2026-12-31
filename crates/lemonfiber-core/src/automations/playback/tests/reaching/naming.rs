//! What a play that goes on is kept under where the history is deleted, turned off or on.

use super::*;

/// A media server on which `sessions` play.
fn playing_now(sessions: &[crate::ports::service::Streaming]) -> Arc<Fake> {
    Fake::by_path(vec![
        ready(),
        (
            media::serve("sessions"),
            answered(&serde_json::to_value(sessions).unwrap_or_default()),
        ),
        (media::serve("played"), answered(&serde_json::json!([]))),
    ])
}

/// The same as [`heard_at`], the media server answering `title` when asked what an item is.
pub(super) async fn heard_with(
    ctx: &mut Ctx,
    seconds: u64,
    sessions: &[crate::ports::service::Streaming],
    title: Answer,
) {
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(seconds);
    let asked = ctx.clone().with_http(Fake::by_path(vec![
        ready(),
        (
            media::serve("sessions"),
            answered(&serde_json::to_value(sessions).unwrap_or_default()),
        ),
        (media::serve("title"), title),
    ]));
    let server = served(&asked).await;
    assert!(woke(&asked, server.as_ref()).await.is_ok());
}

/// Wake once with `sessions` playing, `seconds` after the fixture clock's moment.
pub(super) async fn heard_at(
    ctx: &mut Ctx,
    seconds: u64,
    sessions: &[crate::ports::service::Streaming],
) {
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(seconds);
    let asked = ctx.clone().with_http(playing_now(sessions));
    let server = served(&asked).await;
    assert!(woke(&asked, server.as_ref()).await.is_ok());
}

#[tokio::test]
async fn nothing_kept_after_a_deletion_names_a_title_or_joins_a_play_to_a_member() {
    let (_project, mut ctx) = reporting(
        "playback-forget-whole",
        reporting_plays(
            &serde_json::to_value(vec![played(
                lemonfiber_fixtures::ports::moment(0).earlier(DAY),
            )])
            .unwrap_or_default(),
        ),
    );
    listening(&ctx, false);
    let server = served(&ctx).await;
    assert_eq!(paged(&ctx, server.as_ref()).await.ok(), Some(false));
    let paused = session(300, true);
    heard_at(&mut ctx, 0, std::slice::from_ref(&paused)).await;
    assert_eq!(mine(&ctx), Some((HistoryState::Kept, 2)));

    let idle = u64::from(crate::settings::cleanup_idle_days(&ctx));
    let from = record::day_of(ctx.stamp()).later((idle + 1) * DAY);
    for confirm in [false, true] {
        let forgetting = super::super::super::forgetting::forgotten(&ctx, confirm);
        assert!(
            forgetting
                .as_ref()
                .is_ok_and(|one| one.plays == 2 && one.cleanup_from == Some(from)),
            "{forgetting:?}"
        );
    }
    let names_nothing = |kept: &str| {
        for said in ["sintel", "Sintel", ACCOUNT] {
            assert!(!kept.contains(said), "{said}: {kept}");
        }
    };
    names_nothing(&everything(&ctx));
    let sessions = [paused.clone()];
    heard_at(&mut ctx, 30, &sessions).await;
    assert_eq!(mine(&ctx), Some((HistoryState::Kept, 0)));
    heard_at(&mut ctx, 60, &[]).await;
    heard_at(&mut ctx, 90, &sessions).await;
    assert_eq!(mine(&ctx), Some((HistoryState::Kept, 0)), "the same play");
    names_nothing(&everything(&ctx));

    heard_at(&mut ctx, 420, &[]).await;
    heard_at(&mut ctx, 600, &sessions).await;
    assert_eq!(mine(&ctx), Some((HistoryState::Kept, 1)), "a later play");
}

/// A record that names the title it last recorded another way is read, and lets go of it.
#[test]
fn a_deletion_takes_the_title_out_of_a_record_written_another_way() {
    let (_project, ctx) = machine("playback-forget-written-otherwise");
    let kept = record::at(&ctx).unwrap_or_else(|| unreachable!());
    let written = serde_json::json!({ "recorded": {
        "session": "ps1", "filed": at(0), "account": ACCOUNT, "item": "sintel",
    } });
    assert!(std::fs::create_dir_all(&kept).is_ok());
    assert!(std::fs::write(kept.join(RECORDER), written.to_string()).is_ok());

    let deleted = super::super::super::forgetting::forgotten(&ctx, true);

    assert!(deleted.is_ok(), "{deleted:?}");
    let kept = everything(&ctx);
    assert!(
        !kept.contains("sintel") && !kept.contains(ACCOUNT),
        "{kept}"
    );
}

#[tokio::test]
async fn while_history_is_off_a_play_going_on_is_kept_as_counting_it_needs_until_it_is_gone() {
    let (_project, mut ctx) = machine_reporting("playback-off-midway");
    let sessions = [session(300, false)];
    heard_at(&mut ctx, 0, &sessions).await;
    let on = ctx.today();
    let before = record::day(&ctx, on).unwrap_or_default().plays;
    assert_eq!(before.len(), 1);

    members_history(&ctx, "off");
    heard_at(&mut ctx, 30, &sessions).await;
    let running = record::recorder(&ctx).unwrap_or_default().running;
    let kept = running.values().next().cloned();
    assert!(kept.is_some_and(|one| one.row.is_none() && one.paused_since.is_none()));
    let day = record::day(&ctx, on).unwrap_or_default();
    assert_eq!(day.plays, before);
    assert_eq!((day.totals.plays, day.totals.seconds), (1, 30));

    heard_at(&mut ctx, 60, &[]).await;
    assert!(record::recorder(&ctx)
        .unwrap_or_default()
        .running
        .is_empty());
    assert!(!everything(&ctx).contains("ps1"));
}

/// A machine whose media server reports playback, answering as each wake says.
pub(super) fn machine_reporting(name: &str) -> (Scratch, Ctx) {
    reporting(name, playing_now(&[]))
}

#[tokio::test]
async fn a_play_that_was_gone_a_moment_goes_on_and_another_title_on_its_session_is_another_play() {
    let (_project, mut ctx) = machine_reporting("playback-goes-on");
    let first = session(300, false);
    heard_at(&mut ctx, 0, std::slice::from_ref(&first)).await;
    heard_at(&mut ctx, 30, &[]).await;
    let mut again = first.clone();
    again.session = "ps2".to_owned();
    heard_at(&mut ctx, 60, std::slice::from_ref(&again)).await;
    let totals = |ctx: &Ctx| {
        let day = record::day(ctx, ctx.today()).unwrap_or_default();
        (day.totals.plays, day.plays.len())
    };
    assert_eq!(totals(&ctx), (1, 1));

    let mut other = again.clone();
    other.item.id = "spring".to_owned();
    heard_at(&mut ctx, 90, &[other.clone(), first.clone()]).await;
    assert_eq!(totals(&ctx), (2, 2), "one goes on under another session");
    let mut beside = first;
    beside.session = "ps3".to_owned();
    heard_at(&mut ctx, 120, &[other, session(300, false), beside]).await;
    assert_eq!(totals(&ctx), (3, 3), "two at once are two plays");
}

/// The setting is read once the record is held: turned off while the media server was
/// answering, it is off for what that answer says.
#[tokio::test]
async fn history_turned_off_while_the_media_server_answers_keeps_nothing_under_a_member() {
    let (_project, ctx) = machine_reporting("playback-off-meanwhile");
    let off = ctx.clone();
    let answering = playing_now(&[session(300, false)]);
    let ctx = ctx.with_http(Fake::handing(move |request| {
        let (off, answering) = (off.clone(), Arc::clone(&answering));
        Box::pin(async move {
            if request.url.contains("sessions") {
                members_history(&off, "off");
            }
            crate::ports::Http::send(answering.as_ref(), &request).await
        })
    }));
    let server = served(&ctx).await;
    assert!(woke(&ctx, server.as_ref()).await.is_ok());
    let day = record::day(&ctx, ctx.today()).unwrap_or_default();
    assert_eq!((day.totals.plays, day.plays.len()), (1, 0));
}

#[tokio::test]
async fn a_setting_of_history_that_cannot_be_read_counts_as_off_and_that_is_said() {
    let (_project, mut ctx) = machine_reporting("playback-setting-unread");
    members_history(&ctx, "maybe");
    heard_at(&mut ctx, 0, &[session(300, false)]).await;
    assert_eq!(mine(&ctx), Some((HistoryState::Off, 0)));
    let shown = asked(&ctx, PlaybackStatsAction::Show).await;
    assert!(shown
        .and_then(|report| report.history_unread)
        .is_some_and(|why| why.contains("LEMONFIBER_MEMBER_HISTORY")));

    let settings = ctx.settings.env_file.clone().unwrap_or_default();
    let settings = settings.with_file_name(crate::config::paths::SETTINGS);
    assert!(std::fs::write(settings, "{").is_ok());
    assert_eq!(mine(&ctx), Some((HistoryState::Off, 0)));
    assert_eq!(
        record::day(&ctx, ctx.today())
            .unwrap_or_default()
            .plays
            .len(),
        0
    );
}
