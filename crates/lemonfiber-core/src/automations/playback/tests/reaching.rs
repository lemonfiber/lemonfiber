//! Playback statistics on a stack whose media server reports playback, asked over its contract.

use std::sync::Arc;

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::upstream::Upstream;

use super::super::record::{self, Recorded, RECORDER};
use super::super::recording::{paged, woke, PAGE, PAGE_PAUSE, WAKE};
use super::super::{answered as counted, proving, rested, turned_off, woken, SESSIONS};
use super::{at, machine, session, ACCOUNT};
use crate::app::{Ctx, Outcome, PlaybackStatsAction};
use crate::automations::fixtures::{answered, ready, unregistered};
use crate::automations::{listed, Came};
use crate::instant::DAY;
use crate::model::{AutomationKind, HistoryState, PlaybackState, PlaybackStatsReport, ProofState};
use crate::test_support::media;

/// A machine whose media server moved into its plugin, its adapter speaking playback
/// reporting and answering as `http` does.
fn reporting(name: &str, http: Arc<Fake>) -> (Scratch, Ctx) {
    declaring(name, http, SESSIONS.since)
}

/// A machine whose media server moved into its plugin, its adapter declaring `minor` of its
/// contract and answering as `http` does.
fn declaring(name: &str, http: Arc<Fake>, minor: u32) -> (Scratch, Ctx) {
    let (project, ctx) = machine(name);
    let ctx = media::reaching(ctx).with_http(http);
    let register =
        crate::app::plugins::read(&ctx).unwrap_or_else(|_| crate::plugin::Register::empty());
    let mut rewritten = crate::plugin::Register::empty();
    for one in register.installed() {
        let mut one = one.clone();
        for placed in one
            .services
            .iter_mut()
            .filter(|placed| placed.service == media::ADAPTER)
        {
            placed
                .speaks
                .retain(|spoken| !spoken.starts_with(serve::CAPABILITY));
            placed
                .speaks
                .push(format!("{}@{}.{minor}", serve::CAPABILITY, serve::MAJOR));
            let speaks = placed.speaks.clone();
            crate::test_support::adapted::restated(placed, speaks);
        }
        let _ = rewritten.record(one);
    }
    let _ = crate::app::record::keep(crate::app::plugins::kept_at(&ctx).as_deref(), &rewritten);
    (project, ctx)
}

/// A media server answering its readiness, with one session playing and nothing played before.
fn playing() -> Arc<Fake> {
    let sessions = serde_json::to_value(vec![session(300, false)]).unwrap_or_default();
    Fake::by_path(vec![
        ready(),
        (media::serve("sessions"), answered(&sessions)),
        (media::serve("played"), answered(&serde_json::json!([]))),
    ])
}

/// Record that members' viewing history is off on `ctx`'s machine.
fn members_history_off(ctx: &Ctx) {
    let settings = ctx.settings.env_file.as_deref().map_or_else(
        || unreachable!(),
        |env| env.with_file_name(crate::config::paths::SETTINGS),
    );
    let off = [(crate::settings::own::MEMBER_HISTORY, Some("off"))].into();
    assert!(crate::settings::store::recorded(&settings, &off).is_ok());
}

/// The statistics `action` answers with.
async fn asked(ctx: &Ctx, action: PlaybackStatsAction) -> Option<PlaybackStatsReport> {
    match counted(ctx, action).await {
        Ok(Outcome::PlaybackStats(report)) => Some(report),
        _ => None,
    }
}

#[tokio::test]
async fn a_stack_whose_media_server_reports_playback_lists_the_statistics_and_proves_them() {
    let (_project, ctx) = reporting("playback-reporting", playing());

    let automations = listed(&ctx)
        .await
        .unwrap_or_else(|problem| unreachable!("{problem:?}"));
    assert!(
        automations
            .automations
            .iter()
            .any(|one| one.kind == AutomationKind::PlaybackStats),
        "{:?}",
        automations.automations
    );
    let shown = asked(&ctx, PlaybackStatsAction::Show).await;
    assert_eq!(
        shown.map(|report| report.state),
        Some(PlaybackState::Verifying)
    );

    woken(&ctx, tokio::time::Instant::now())
        .await
        .unwrap_or_else(|_| unreachable!());
    let proved = asked(&ctx, PlaybackStatsAction::Prove).await;
    assert_eq!(
        proved.map(|report| report.proof.state),
        Some(ProofState::Working)
    );
    let shown = asked(&ctx, PlaybackStatsAction::Show)
        .await
        .unwrap_or_else(|| unreachable!());
    assert_eq!(shown.days.len(), 1);
    assert_eq!(shown.days.first().map(|day| day.plays), Some(1));
}

#[tokio::test]
async fn a_media_server_declaring_the_minor_below_what_is_played_has_no_statistics() {
    let answered_at = SESSIONS.since;
    for (minor, state) in [
        (answered_at.saturating_sub(1), PlaybackState::Unconfigured),
        (answered_at, PlaybackState::Verifying),
    ] {
        let (_project, ctx) = declaring(&format!("playback-minor-{minor}"), playing(), minor);
        let automations = listed(&ctx)
            .await
            .unwrap_or_else(|problem| unreachable!("{problem:?}"));
        assert_eq!(
            automations
                .automations
                .iter()
                .any(|one| one.kind == AutomationKind::PlaybackStats),
            state != PlaybackState::Unconfigured,
            "minor {minor}"
        );
        let shown = asked(&ctx, PlaybackStatsAction::Show).await;
        assert_eq!(
            shown.map(|report| report.state),
            Some(state),
            "minor {minor}"
        );
    }
}

#[tokio::test]
async fn a_media_server_that_does_not_answer_is_heard_as_unanswered_and_proves_nothing() {
    let (_project, ctx) = reporting(
        "playback-silent",
        Fake::by_path(vec![
            ready(),
            (media::serve("sessions"), Answer::reply(500, "")),
            (media::serve("played"), Answer::reply(500, "")),
        ]),
    );

    woken(&ctx, tokio::time::Instant::now())
        .await
        .unwrap_or_else(|_| unreachable!());
    assert!(record::recorder(&ctx).unwrap_or_default().unanswered);
    let proved = asked(&ctx, PlaybackStatsAction::Prove).await;
    assert_eq!(
        proved.map(|report| report.proof.state),
        Some(ProofState::Unknown)
    );
}

#[tokio::test]
async fn a_media_server_that_cannot_be_asked_is_heard_as_unanswered() {
    let (_project, ctx) = reporting("playback-unkeyed", playing());
    if let Some(key) = media::key_at(&ctx) {
        let _ = std::fs::remove_file(key);
    }

    woken(&ctx, tokio::time::Instant::now())
        .await
        .unwrap_or_else(|_| unreachable!());
    assert!(record::recorder(&ctx).unwrap_or_default().unanswered);
    assert_eq!(
        asked(&ctx, PlaybackStatsAction::Show)
            .await
            .map(|report| report.stale),
        Some(true)
    );
}

#[tokio::test]
async fn a_stack_whose_plugins_cannot_be_read_runs_no_statistics() {
    let (_project, ctx) = machine("playback-unregistered");
    unregistered(&ctx);

    woken(&ctx, tokio::time::Instant::now())
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(
        asked(&ctx, PlaybackStatsAction::Show)
            .await
            .map(|report| report.state),
        Some(PlaybackState::Unconfigured)
    );
}

#[tokio::test]
async fn recording_stops_at_a_record_it_cannot_read() {
    let (_project, ctx) = reporting("playback-unreadable", playing());
    let kept = record::at(&ctx).unwrap_or_else(|| unreachable!());
    let _ = std::fs::create_dir_all(&kept);
    let _ = std::fs::write(kept.join(RECORDER), "not a record");

    assert!(counted(&ctx, PlaybackStatsAction::Record).await.is_err());
    assert!(matches!(
        proving::proved(&ctx, None).await,
        Came::Unknown { .. }
    ));
}

#[tokio::test(start_paused = true)]
async fn a_wake_takes_a_page_of_the_backfill_while_it_has_time_left_and_rests_out_the_rest() {
    let full: Vec<_> = (0..u64::from(PAGE))
        .map(|second| crate::ports::service::Played {
            account: ACCOUNT.to_owned(),
            item: super::item(),
            started: at(0).earlier(1_000 - second),
            position: Some(60),
            runtime: Some(888),
            device: "Phone".to_owned(),
        })
        .collect();
    let (_project, ctx) = reporting(
        "playback-paging",
        Fake::by_path(vec![
            ready(),
            (media::serve("sessions"), answered(&serde_json::json!([]))),
            (
                media::serve("played"),
                answered(&serde_json::to_value(&full).unwrap_or_default()),
            ),
        ]),
    );
    record::keep_recorder(
        &ctx,
        &record::Recorder {
            listening_since: Some(at(0)),
            ..record::Recorder::default()
        },
    )
    .unwrap_or_else(|_| unreachable!());

    let began = tokio::time::Instant::now();
    woken(&ctx, began).await.unwrap_or_else(|_| unreachable!());
    assert!(began.elapsed() >= PAGE_PAUSE);
    rested(Some(began)).await;
    assert!(began.elapsed() >= WAKE);
}

#[tokio::test]
async fn the_proof_reads_the_server_and_is_unknown_where_the_record_cannot_be_read() {
    let (_project, ctx) = machine("playback-proving");
    woke(&ctx, &Upstream::default())
        .await
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(
        proving::proved(&ctx, Some(&Upstream::default())).await,
        Came::Working
    );

    let kept = record::at(&ctx).unwrap_or_else(|| unreachable!());
    let _ = std::fs::write(kept.join(RECORDER), "not a record");
    assert!(matches!(
        proving::proved(&ctx, Some(&Upstream::default())).await,
        Came::Unknown { .. }
    ));
}

#[test]
fn a_play_recorded_on_no_day_or_on_a_day_that_cannot_be_read_is_not_read_back() {
    let (_project, ctx) = machine("playback-held");
    let sessions = vec![session(300, false)];
    let recorder = |filed| record::Recorder {
        recorded: Some(Recorded {
            filed,
            ..record::recorded_of(&session(300, false), at(0))
        }),
        ..record::Recorder::default()
    };
    assert!(matches!(
        proving::held(
            &ctx,
            &recorder(crate::instant::Instant::from_seconds(u64::MAX)),
            &sessions
        ),
        Came::Unproven { .. }
    ));

    let on = at(0).day().unwrap_or_else(|| ctx.today());
    let days = record::at(&ctx)
        .unwrap_or_else(|| unreachable!())
        .join("days");
    let _ = std::fs::create_dir_all(&days);
    let _ = std::fs::write(days.join(format!("{on}.json")), "not a day");
    assert!(matches!(
        proving::held(&ctx, &recorder(at(0)), &sessions),
        Came::Unknown { .. }
    ));
}

#[test]
fn turning_members_history_off_answers_off() {
    let (_project, ctx) = machine("playback-off");
    members_history_off(&ctx);

    assert!(turned_off(&ctx).is_ok());
    assert_eq!(
        super::super::watched(&ctx, ACCOUNT)
            .map(|history| history.state)
            .ok(),
        Some(HistoryState::Off)
    );
}

#[test]
fn hiding_a_history_keeps_who_hid_it_and_showing_it_again_lets_them_go() {
    let (_project, ctx) = machine("playback-hide");
    let hidden = super::super::hidden(&ctx, ACCOUNT, true).map(|history| history.state);
    assert_eq!(hidden.ok(), Some(HistoryState::Hidden));
    let shown = super::super::hidden(&ctx, ACCOUNT, false).map(|history| history.state);
    assert_eq!(shown.ok(), Some(HistoryState::Kept));
}

/// The media server `ctx` asks over its contract.
async fn served(ctx: &Ctx) -> Arc<dyn serve::Fills> {
    match super::super::reached(ctx).await {
        (_, Some(server)) => server,
        (_, None) => unreachable!("the moved media server is asked over its contract"),
    }
}

/// A play of the account the sessions play under, started at `started`.
fn played(started: crate::instant::Instant) -> crate::ports::service::Played {
    crate::ports::service::Played {
        account: ACCOUNT.to_owned(),
        item: super::item(),
        started,
        position: Some(60),
        runtime: Some(888),
        device: "Phone".to_owned(),
    }
}

/// A media server answering every page of its playback reporting with `plays`.
fn reporting_plays(plays: &serde_json::Value) -> Arc<Fake> {
    Fake::by_path(vec![
        ready(),
        (media::serve("sessions"), answered(&serde_json::json!([]))),
        (media::serve("played"), answered(plays)),
    ])
}

/// The recorder listening since the fixture clock's moment, `done` or not.
fn listening(ctx: &Ctx, done: bool) {
    let kept = record::keep_recorder(
        ctx,
        &record::Recorder {
            listening_since: Some(lemonfiber_fixtures::ports::moment(0)),
            done,
            ..record::Recorder::default()
        },
    );
    assert!(kept.is_ok());
}

#[tokio::test]
async fn no_page_is_taken_before_the_recorder_listens_once_the_backfill_is_done_or_unanswered() {
    let (_project, ctx) = reporting(
        "playback-unpaged",
        Fake::by_path(vec![
            ready(),
            (media::serve("played"), Answer::reply(500, "")),
        ]),
    );
    let server = served(&ctx).await;

    assert_eq!(paged(&ctx, server.as_ref()).await.ok(), Some(false));
    listening(&ctx, true);
    assert_eq!(paged(&ctx, server.as_ref()).await.ok(), Some(false));
    listening(&ctx, false);
    assert_eq!(paged(&ctx, server.as_ref()).await.ok(), Some(false));
    assert!(!record::recorder(&ctx).unwrap_or_default().done);
}

#[tokio::test]
async fn a_server_keeping_no_playback_reporting_ends_the_backfill() {
    let (_project, ctx) = reporting("playback-unkept", reporting_plays(&serde_json::Value::Null));
    listening(&ctx, false);
    let server = served(&ctx).await;

    assert_eq!(paged(&ctx, server.as_ref()).await.ok(), Some(false));
    let recorder = record::recorder(&ctx).unwrap_or_default();
    assert!(recorder.done);
    assert_eq!(recorder.reporting, crate::model::PlaybackReporting::NotKept);
}

#[tokio::test]
async fn a_full_page_started_at_one_instant_moves_past_it_and_a_play_on_no_day_is_skipped() {
    let since = lemonfiber_fixtures::ports::moment(0).earlier(DAY);
    let mut plays: Vec<_> = (0..PAGE).map(|_| played(since)).collect();
    plays.insert(
        0,
        played(crate::instant::Instant::from_seconds(u64::MAX - 1)),
    );
    let (_project, ctx) = reporting(
        "playback-one-instant",
        reporting_plays(&serde_json::to_value(&plays).unwrap_or_default()),
    );
    let kept = record::keep_recorder(
        &ctx,
        &record::Recorder {
            listening_since: Some(crate::instant::Instant::from_seconds(u64::MAX)),
            reached: Some(since),
            ..record::Recorder::default()
        },
    );
    assert!(kept.is_ok());
    let server = served(&ctx).await;

    assert_eq!(paged(&ctx, server.as_ref()).await.ok(), Some(true));
    assert_eq!(
        record::recorder(&ctx).unwrap_or_default().reached,
        Some(since.later(1))
    );
}

#[tokio::test]
async fn a_backfill_with_members_history_off_files_its_plays_under_nobody() {
    let (_project, ctx) = reporting(
        "playback-backfill-unnamed",
        reporting_plays(
            &serde_json::to_value(vec![played(
                lemonfiber_fixtures::ports::moment(0).earlier(DAY),
            )])
            .unwrap_or_default(),
        ),
    );
    members_history_off(&ctx);
    listening(&ctx, false);
    let server = served(&ctx).await;

    assert_eq!(paged(&ctx, server.as_ref()).await.ok(), Some(false));
    let plays: Vec<_> = record::days(&ctx)
        .into_iter()
        .filter_map(|on| record::day(&ctx, on).ok())
        .flat_map(|day| day.plays.into_values())
        .collect();
    assert_eq!(plays.len(), 1);
    assert!(plays.iter().all(|play| play.account.is_none()));
}

#[tokio::test]
async fn a_wake_forgets_every_day_older_than_the_days_kept_and_continues_yesterdays_session() {
    let (_project, ctx) = machine("playback-forgetting");
    let long_ago = lemonfiber_fixtures::ports::moment(0)
        .earlier(u64::from(crate::settings::playback_keep_days(&ctx)) * DAY)
        .day()
        .unwrap_or_else(|| unreachable!());
    let yesterday = lemonfiber_fixtures::ports::moment(0)
        .earlier(DAY)
        .day()
        .unwrap_or_else(|| unreachable!());
    assert!(record::keep_day(&ctx, long_ago, &record::Day::default()).is_ok());
    let playing = session(0, false).session;
    let mut continuing = record::Day::default();
    continuing
        .plays
        .insert(playing.clone(), record::Play::default());
    assert!(record::keep_day(&ctx, yesterday, &continuing).is_ok());

    woke(&ctx, &Upstream::default())
        .await
        .unwrap_or_else(|_| unreachable!());

    let days = record::days(&ctx);
    assert!(!days.contains(&long_ago), "{days:?}");
    assert!(days.contains(&yesterday), "{days:?}");
    assert_eq!(
        record::day(&ctx, yesterday)
            .ok()
            .and_then(|day| day.plays.get(&playing).map(|play| play.heard)),
        Some(ctx.stamp())
    );
}

#[tokio::test]
async fn a_rehearsal_keeps_nothing_an_action_would_and_a_backfill_is_asked_for() {
    let (_project, mut ctx) = reporting("playback-rehearsed", playing());
    ctx.dry_run = true;
    for action in [
        PlaybackStatsAction::Backfill,
        PlaybackStatsAction::Prove,
        PlaybackStatsAction::Record,
    ] {
        let report = asked(&ctx, action).await.unwrap_or_else(|| unreachable!());
        assert!(report.rehearsed);
        assert!(!report.backfill.asked);
    }
    assert!(record::proved(&ctx).is_none());
    ctx.dry_run = false;
    let backfill = asked(&ctx, PlaybackStatsAction::Backfill).await;
    assert_eq!(backfill.map(|report| report.backfill.asked), Some(true));
}

#[tokio::test]
async fn the_proof_is_unknown_where_the_server_does_not_say_what_plays() {
    let (_project, ctx) = reporting(
        "playback-proof-unanswered",
        Fake::by_path(vec![
            ready(),
            (media::serve("sessions"), Answer::reply(500, "")),
        ]),
    );
    let server = served(&ctx).await;
    assert!(record::recorder(&ctx).is_ok());
    assert!(matches!(
        proving::proved(&ctx, Some(server.as_ref())).await,
        Came::Unknown { .. }
    ));
}

#[tokio::test]
async fn a_wake_with_members_history_off_lets_go_of_who_played_on_every_day() {
    let (_project, ctx) = super::recorded("playback-wake-unnamed");
    let plain = lemonfiber_fixtures::ports::moment(0)
        .earlier(DAY)
        .day()
        .unwrap_or_else(|| unreachable!());
    assert!(record::keep_day(&ctx, plain, &record::Day::default()).is_ok());
    members_history_off(&ctx);

    woke(&ctx, &Upstream::default())
        .await
        .unwrap_or_else(|_| unreachable!());

    let plays: Vec<_> = record::days(&ctx)
        .into_iter()
        .filter_map(|on| record::day(&ctx, on).ok())
        .flat_map(|day| day.plays.into_values())
        .collect();
    assert!(!plays.is_empty());
    assert!(plays.iter().all(|play| !play.is_members()));
}

/// A media server that does not answer is the statistics' own news; a record that cannot be
/// read is a wake that came to nothing, and ends the run.
#[tokio::test(start_paused = true)]
async fn the_recorder_keeps_what_each_of_its_wakes_came_to() {
    let (_project, ctx) = reporting("playback-wakes", playing());
    let ran = tokio::time::timeout(WAKE / 2, counted(&ctx, PlaybackStatsAction::Record)).await;
    assert!(ran.is_err(), "the recorder goes on");
    assert_eq!(crate::test_support::woke(&ctx, "playback"), (true, None));

    let (_project, broken) = reporting("playback-wakes-broken", playing());
    let at = record::at(&broken).map(|directory| directory.join(RECORDER));
    assert!(at.is_some_and(|at| std::fs::create_dir_all(at).is_ok()));
    assert!(counted(&broken, PlaybackStatsAction::Record).await.is_err());
    let (completed, why) = crate::test_support::woke(&broken, "playback");
    assert!(!completed && why.is_some());
}

/// Every service on `ctx`'s machine with `change` made to what it states it offers, the minor it
/// declares left as it is.
fn stating(ctx: &Ctx, change: impl Fn(&mut lemonfiber_contract::Offers)) {
    let register =
        crate::app::plugins::read(ctx).unwrap_or_else(|_| crate::plugin::Register::empty());
    let mut rewritten = crate::plugin::Register::empty();
    for one in register.installed() {
        let mut one = one.clone();
        for placed in &mut one.services {
            change(&mut placed.offers);
        }
        let _ = rewritten.record(one);
    }
    let kept = crate::app::plugins::kept_at(ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &rewritten).is_ok());
}

#[tokio::test]
async fn a_media_server_that_states_nothing_has_no_statistics_whatever_minor_it_declares() {
    let (_project, ctx) = reporting("playback-unstated", playing());
    stating(&ctx, |offers| offers.clear());

    let shown = asked(&ctx, PlaybackStatsAction::Show).await;

    assert_eq!(
        shown.map(|report| report.state),
        Some(PlaybackState::Unconfigured)
    );
}

/// The adapter declares the minor `sessions` came with and refuses it, as one does that knows an
/// operation its server cannot do. Nothing is recorded and the server is not asked.
#[tokio::test]
async fn a_media_server_that_refuses_what_is_played_has_no_statistics_and_no_recorder() {
    let http = playing();
    let (_project, ctx) = reporting("playback-refused", http.clone());
    let contract = lemonfiber_contract::spoken(SESSIONS.capability, SESSIONS.major);
    stating(&ctx, |offers| {
        if let Some(offered) = offers.get_mut(&contract) {
            offered.operations.remove(SESSIONS.operation);
        }
    });

    let shown = asked(&ctx, PlaybackStatsAction::Show).await;
    assert_eq!(
        shown.map(|report| report.state),
        Some(PlaybackState::Unconfigured)
    );
    let automations = listed(&ctx)
        .await
        .unwrap_or_else(|problem| unreachable!("{problem:?}"));
    assert!(automations
        .automations
        .iter()
        .all(|one| one.kind != AutomationKind::PlaybackStats));

    woken(&ctx, tokio::time::Instant::now())
        .await
        .unwrap_or_else(|_| unreachable!());
    let asked_for = http.requests();
    assert!(
        asked_for.iter().all(|one| !one.url.contains("sessions")),
        "{asked_for:?}"
    );
    assert_eq!(record::days(&ctx).len(), 0);
}
