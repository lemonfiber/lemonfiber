//! Playback statistics on a stack whose media server reports playback, asked over its contract.

use std::sync::Arc;

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::upstream::Upstream;

use super::super::backfill::{paged, PAGE, PAGE_PAUSE};
use super::super::listening::Unheard;
use super::super::record::{self, Recorded, RECORDER};
use super::super::recording::{woke, WAKE};
use super::super::{answered as counted, proving, rested, woken, SESSIONS};
use super::{at, machine, session, ACCOUNT};
use crate::app::{Ctx, Outcome, PlaybackStatsAction};
use crate::automations::fixtures::{answered, ready, unregistered};
use crate::automations::{listed, Came};
use crate::instant::DAY;
use crate::model::{
    AutomationKind, Forgetting, HistoryForgetting, HistoryState, PlaybackState,
    PlaybackStatsReport, ProofState,
};
use crate::test_support::media;

mod doubting;
mod forgetting;
mod naming;
mod placing;

/// A machine whose media server moved into its plugin, its adapter speaking playback
/// reporting and answering as `http` does.
fn reporting(name: &str, http: Arc<Fake>) -> (Scratch, Ctx) {
    declaring(name, http, SESSIONS.since().unwrap_or_default())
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
    let answered_at = SESSIONS.since().unwrap_or_default();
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
            started: lemonfiber_fixtures::ports::moment(0).earlier(1_000 - second),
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
            unheard: unheard_until(lemonfiber_fixtures::ports::moment(0)),
            answered: Some(lemonfiber_fixtures::ports::moment(0)),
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
    let recorder = |counted| record::Recorder {
        recorded: Some(Recorded {
            counted,
            ..super::last("a row")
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

/// Record whether members' viewing history is `kept`, on or off, on `ctx`'s machine.
fn members_history(ctx: &Ctx, kept: &str) {
    let settings = ctx.settings.env_file.as_deref().map_or_else(
        || unreachable!(),
        |env| env.with_file_name(crate::config::paths::SETTINGS),
    );
    let one = [(crate::settings::own::MEMBER_HISTORY, Some(kept))].into();
    assert!(crate::settings::store::recorded(&settings, &one).is_ok());
}

/// Whether [`ACCOUNT`]'s own history is kept, and how many plays it answers.
fn mine(ctx: &Ctx) -> Option<(HistoryState, usize)> {
    super::super::watched(ctx, ACCOUNT)
        .ok()
        .map(|history| (history.state, history.plays.len()))
}

/// A machine holding one play by [`ACCOUNT`] of the day before the clock's.
fn played_yesterday(name: &str) -> (Scratch, Ctx) {
    let (project, ctx) = machine(name);
    let began = lemonfiber_fixtures::ports::moment(0).earlier(DAY);
    let mut day = record::Day::default();
    super::folded(&mut day, None, &session(444, false), began, true);
    let on = began.day().unwrap_or_else(|| unreachable!());
    assert!(record::keep_day(&ctx, on, &day).is_ok());
    (project, ctx)
}

#[tokio::test]
async fn history_turned_off_is_answered_to_nobody_and_answered_again_once_turned_on() {
    let (_project, ctx) = played_yesterday("playback-off-and-on");
    assert_eq!(mine(&ctx), Some((HistoryState::Kept, 1)));

    members_history(&ctx, "off");
    assert!(woke(&ctx, &Upstream::default()).await.is_ok());
    assert_eq!(mine(&ctx), Some((HistoryState::Off, 0)));

    members_history(&ctx, "on");
    assert_eq!(mine(&ctx), Some((HistoryState::Kept, 1)));
}

#[tokio::test]
async fn deleting_the_history_says_how_many_plays_would_go_until_it_is_agreed_to() {
    let (_project, mut ctx) = super::recorded("playback-forget-unconfirmed");
    let unconfirmed = Some(HistoryForgetting {
        state: Forgetting::Unconfirmed,
        plays: 1,
        cleaned: 0,
        cleanup_from: None,
    });
    let asking = PlaybackStatsAction::Forget { confirm: false };
    let agreeing = PlaybackStatsAction::Forget { confirm: true };

    let asked_first = asked(&ctx, asking).await.and_then(|one| one.forgetting);
    assert_eq!(asked_first, unconfirmed);
    ctx.dry_run = true;
    let rehearsed = asked(&ctx, agreeing).await.and_then(|one| one.forgetting);
    assert_eq!(rehearsed, unconfirmed);
    assert_eq!(mine(&ctx), Some((HistoryState::Kept, 1)));
}

#[tokio::test]
async fn deleting_the_history_takes_every_members_play_and_keeps_the_totals() {
    let (_project, ctx) = super::recorded("playback-forget");
    let deleted = asked(&ctx, PlaybackStatsAction::Forget { confirm: true })
        .await
        .unwrap_or_else(|| unreachable!());

    assert_eq!(
        deleted.forgetting,
        Some(HistoryForgetting {
            state: Forgetting::Done,
            plays: 1,
            cleaned: 0,
            cleanup_from: None,
        })
    );
    assert_eq!(deleted.days.first().map(|day| day.plays), Some(1));
    assert_eq!(mine(&ctx), Some((HistoryState::Kept, 0)));
    let last = record::recorder(&ctx).unwrap_or_default().recorded;
    assert!(last.is_some_and(|last| last.named.is_none()));
    let again = asked(&ctx, PlaybackStatsAction::Forget { confirm: true }).await;
    assert_eq!(
        again.and_then(|one| one.forgetting).map(|one| one.plays),
        Some(0)
    );
}

#[tokio::test]
async fn a_day_that_cannot_be_read_keeps_no_other_from_being_deleted_and_is_named() {
    let (_project, ctx) = super::recorded("playback-forget-unreadable");
    let days = record::at(&ctx)
        .unwrap_or_else(|| unreachable!())
        .join("days");
    let _ = std::fs::write(days.join("2026-01-01.json"), "not a day");

    let asking = PlaybackStatsAction::Forget { confirm: false };
    let deleting = PlaybackStatsAction::Forget { confirm: true };
    assert_eq!(
        super::super::forgetting::forgotten(&ctx, false)
            .map(|one| one.plays)
            .ok(),
        Some(1)
    );
    assert!(
        counted(&ctx, asking).await.is_err(),
        "the totals cannot be read"
    );
    let refused = counted(&ctx, deleting).await.err();
    assert!(
        refused.as_ref().is_some_and(|problem| problem.code
            == crate::error::codes::automation::HISTORY_LEFT
            && problem.summary.contains("2026-01-01")
            && problem.meaning.contains("1 plays")),
        "{refused:?}"
    );
    let on = at(0).day().unwrap_or_else(|| ctx.today());
    let day = record::day(&ctx, on).unwrap_or_default();
    assert!(day.plays.is_empty() && day.totals.plays == 1);
}

#[test]
fn days_that_cannot_be_listed_are_not_said_to_be_none() {
    let (_project, ctx) = machine("playback-unlisted");
    assert_eq!(record::days(&ctx).ok(), Some(Vec::new()));
    let kept = record::at(&ctx).unwrap_or_else(|| unreachable!());
    let _ = std::fs::create_dir_all(&kept);
    let _ = std::fs::write(kept.join("days"), "in the way");
    assert!(record::days(&ctx).is_err());
    assert!(super::super::forgetting::forgotten(&ctx, true).is_err());
}

/// Everything kept in the playback directory of `ctx`, as text.
fn everything(ctx: &Ctx) -> String {
    let kept = record::at(ctx).unwrap_or_else(|| unreachable!());
    let files = |dir: std::path::PathBuf| std::fs::read_dir(dir).into_iter().flatten().flatten();
    files(kept.join("days"))
        .chain(files(kept))
        .filter_map(|entry| {
            let text = std::fs::read_to_string(entry.path()).ok()?;
            Some(format!("{} {text}\n", entry.path().display()))
        })
        .collect::<Vec<_>>()
        .concat()
}

#[tokio::test]
async fn a_page_cut_within_one_second_leaves_that_second_to_the_next_page() {
    let first = lemonfiber_fixtures::ports::moment(0).earlier(DAY);
    let mut plays: Vec<_> = (0..PAGE - 1).map(|_| played(first)).collect();
    plays.push(played(first.later(9)));
    let (_project, ctx) = reporting(
        "playback-page-cut",
        reporting_plays(&serde_json::to_value(&plays).unwrap_or_default()),
    );
    listening(&ctx, false);
    let server = served(&ctx).await;
    assert_eq!(paged(&ctx, server.as_ref()).await.ok(), Some(true));
    assert_eq!(
        record::recorder(&ctx).unwrap_or_default().reached,
        Some(first)
    );
    let on = first.day().unwrap_or_else(|| ctx.today());
    let day = record::day(&ctx, on).unwrap_or_default();
    assert_eq!(day.totals.plays, u64::from(PAGE) - 1);
    assert_eq!(day.reported, Some(first));

    let rest = ctx.with_http(reporting_plays(
        &serde_json::to_value(vec![played(first.later(9))]).unwrap_or_default(),
    ));
    let server = served(&rest).await;
    assert_eq!(paged(&rest, server.as_ref()).await.ok(), Some(false));
    let day = record::day(&rest, on).unwrap_or_default();
    assert_eq!((day.totals.plays, day.reported), (u64::from(PAGE), None));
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

/// Everything before `until`, when the media server was first heard, still to be filled in.
fn unheard_until(until: crate::instant::Instant) -> std::collections::VecDeque<Unheard> {
    let from = crate::instant::Instant::EPOCH;
    [Unheard { from, until }].into()
}

/// The recorder listening since the fixture clock's moment, its backfill `done` or not.
fn listening(ctx: &Ctx, done: bool) {
    let since = lemonfiber_fixtures::ports::moment(0);
    let kept = record::keep_recorder(
        ctx,
        &record::Recorder {
            listening_since: Some(since),
            answered: Some(since),
            unheard: unheard_until(since),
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
    let plays: Vec<_> = (0..PAGE).map(|_| played(since)).collect();
    let (_project, ctx) = reporting(
        "playback-one-instant",
        reporting_plays(&serde_json::to_value(&plays).unwrap_or_default()),
    );
    let kept = record::keep_recorder(
        &ctx,
        &record::Recorder {
            unheard: unheard_until(crate::instant::Instant::from_seconds(u64::MAX)),
            ..record::Recorder::default()
        },
    );
    assert!(kept.is_ok());
    let server = served(&ctx).await;

    assert_eq!(paged(&ctx, server.as_ref()).await.ok(), Some(true));
    assert_eq!(
        record::recorder(&ctx).unwrap_or_default().reached,
        Some(since)
    );
    let undated = played(crate::instant::Instant::from_seconds(u64::MAX - 1));
    let ctx = ctx.with_http(reporting_plays(
        &serde_json::to_value(vec![undated]).unwrap_or_default(),
    ));
    let server = served(&ctx).await;
    assert_eq!(paged(&ctx, server.as_ref()).await.ok(), Some(false));
    assert_eq!(
        record::days(&ctx).unwrap_or_default(),
        since.day().into_iter().collect::<Vec<_>>()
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
    members_history(&ctx, "off");
    listening(&ctx, false);
    let server = served(&ctx).await;

    assert_eq!(paged(&ctx, server.as_ref()).await.ok(), Some(false));
    let days: Vec<_> = record::days(&ctx)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|on| record::day(&ctx, on).ok())
        .collect();
    assert!(matches!(days.as_slice(), [day] if day.plays.is_empty() && day.totals.plays == 1));
    let kept = everything(&ctx);
    assert!(!kept.contains("sintel"), "{kept}");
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
    let late = lemonfiber_fixtures::ports::moment(0).earlier(DAY);
    let mut continuing = record::Day::default();
    let sessions = crate::ports::service::Reporting::sessions(&Upstream::default())
        .await
        .unwrap_or_default();
    let mut running = std::collections::BTreeMap::new();
    for session in &sessions {
        let one = super::folded(&mut continuing, None, session, late, true);
        running.insert(session.session.clone(), one);
    }
    assert!(!running.is_empty());
    assert!(record::keep_day(&ctx, yesterday, &continuing).is_ok());
    let kept = record::keep_recorder(
        &ctx,
        &record::Recorder {
            running,
            ..record::Recorder::default()
        },
    );
    assert!(kept.is_ok());

    woke(&ctx, &Upstream::default())
        .await
        .unwrap_or_else(|_| unreachable!());

    let days = record::days(&ctx).unwrap_or_default();
    assert!(!days.contains(&long_ago), "{days:?}");
    assert!(days.contains(&yesterday), "{days:?}");
    assert_eq!(
        record::day(&ctx, yesterday)
            .unwrap_or_default()
            .plays
            .values()
            .map(|play| play.heard)
            .collect::<Vec<_>>(),
        vec![ctx.stamp(); sessions.len()]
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
async fn a_wake_with_members_history_off_names_nobody_new_and_deletes_nobody_kept() {
    let (_project, ctx) = played_yesterday("playback-wake-unnamed");
    members_history(&ctx, "off");

    woke(&ctx, &Upstream::default())
        .await
        .unwrap_or_else(|_| unreachable!());

    let days: Vec<_> = record::days(&ctx)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|on| record::day(&ctx, on).ok())
        .collect();
    let kept: usize = days.iter().map(|day| day.plays.len()).sum();
    let counted: u64 = days.iter().map(|day| day.totals.plays).sum();
    assert_eq!(kept, 1);
    assert!(counted > 1);
    let last = record::recorder(&ctx).unwrap_or_default().recorded;
    assert!(last.is_some_and(|last| last.named.is_none()));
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
