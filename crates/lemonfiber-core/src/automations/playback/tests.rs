use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::upstream::Upstream;

use super::record::{self, Day, Play, Recorded, Recorder};
use super::recording::{folded, paged, reported, unheard, woke};
use super::watched::completion;
use super::{hidden, proving, state, watched};
use crate::app::Ctx;
use crate::automations::Came;
use crate::config::Settings;
use crate::instant::Instant;
use crate::model::{Completion, HistoryState, PlaybackReporting, PlaybackState, ProofState};
use crate::ports::service::{Medium, Played, PlayedItem, Streaming};

/// When the first session is heard.
const HEARD: u64 = 1_794_594_600;

/// The account the plays are under.
const ACCOUNT: &str = "a7f3";

fn item() -> PlayedItem {
    PlayedItem {
        id: "sintel".to_owned(),
        title: "Sintel".to_owned(),
        series: None,
        episode: None,
        medium: Medium::Film,
    }
}

fn session(position: u64, paused: bool) -> Streaming {
    Streaming {
        session: "ps1".to_owned(),
        account: ACCOUNT.to_owned(),
        item: item(),
        position: Some(position),
        runtime: Some(888),
        paused,
        device: "Phone".to_owned(),
        client: "Jellyfin Android".to_owned(),
    }
}

fn at(seconds: u64) -> Instant {
    Instant::from_seconds(HEARD + seconds)
}

/// A machine whose configuration and data are kept in a scratch directory of its own.
fn machine(name: &str) -> (Scratch, Ctx) {
    let project = Scratch::new(name);
    let env = project.join("config").join(".env");
    let _ = std::fs::create_dir_all(project.join("config"));
    let _ = std::fs::write(&env, "");
    let ctx = crate::test_support::a_context()
        .settings(Settings {
            env_file: Some(env),
            stack_dir: Some(project.join("data").join("stack")),
            ..Settings::default()
        })
        .build();
    (project, ctx)
}

#[test]
fn a_session_heard_again_is_one_play_counted_the_seconds_between() {
    let mut day = Day::default();
    folded(&mut day, &session(0, false), at(0), true);
    folded(&mut day, &session(30, false), at(30), true);
    folded(&mut day, &session(60, false), at(60), true);
    assert_eq!(day.totals.plays, 1);
    assert_eq!(day.totals.seconds, 60);
    let play = day.plays.get("ps1").cloned().unwrap_or_default();
    assert_eq!(play.started, at(0));
    assert_eq!(play.furthest, Some(60));
    assert_eq!(play.account.as_deref(), Some(ACCOUNT));
}

#[test]
fn a_wake_slept_through_counts_no_more_than_a_minute() {
    let mut day = Day::default();
    folded(&mut day, &session(0, false), at(0), true);
    folded(&mut day, &session(3600, false), at(3600), true);
    assert_eq!(day.totals.seconds, 60);
}

#[test]
fn no_time_counts_past_the_first_ten_minutes_of_a_pause() {
    let mut day = Day::default();
    folded(&mut day, &session(0, true), at(0), true);
    for wake in 1..=40 {
        folded(&mut day, &session(0, true), at(wake * 30), true);
    }
    assert_eq!(day.totals.seconds, 600);
    folded(&mut day, &session(30, false), at(41 * 30), true);
    assert_eq!(day.totals.seconds, 630);
    assert_eq!(
        day.plays.get("ps1").and_then(|play| play.paused_since),
        None
    );
}

#[test]
fn a_record_that_cannot_be_held_is_refused_naming_where_it_is_kept() {
    let (project, ctx) = machine("playback-unheld");
    let dir = record::at(&ctx).unwrap_or_default();
    assert!(dir.starts_with(&*project), "{}", dir.display());
    let _ = dir.parent().map(std::fs::create_dir_all);
    assert!(std::fs::write(&dir, "in the way").is_ok());

    let refused = unheard(&ctx).err();

    assert_eq!(
        refused.map(|problem| problem.code),
        Some(crate::error::codes::config::CONFIG_NOT_WRITTEN)
    );
}

#[test]
fn a_record_with_nowhere_to_be_kept_is_refused_saying_so() {
    let ctx = crate::test_support::a_context()
        .settings(Settings::default())
        .build();
    assert_eq!(record::at(&ctx), None);

    let refused = unheard(&ctx).err();

    assert_eq!(
        refused.map(|problem| problem.code),
        Some(crate::error::codes::config::CONFIG_NOWHERE)
    );
}

#[test]
fn a_play_folded_while_history_is_off_names_nobody_and_nothing() {
    let mut day = Day::default();
    folded(&mut day, &session(0, false), at(0), false);
    assert!(day.plays.values().all(|play| !play.is_members()));
    assert_eq!(day.totals.plays, 1);
}

#[test]
fn a_play_going_on_after_history_is_turned_off_is_left_as_it_was_kept_and_counted_once() {
    let mut day = Day::default();
    folded(&mut day, &session(0, false), at(0), true);
    folded(&mut day, &session(30, false), at(30), true);
    let kept = day.plays.get("ps1").cloned();

    let apart = folded(&mut day, &session(60, false), at(60), false);
    folded(&mut day, &session(90, false), at(90), false);

    assert_eq!(day.plays.get("ps1"), kept.as_ref());
    assert_ne!(apart, "ps1");
    let unnamed = day.plays.get(&apart).cloned().unwrap_or_default();
    assert!(!unnamed.is_members());
    assert_eq!((unnamed.started, unnamed.heard), (at(0), at(90)));
    assert_eq!((day.totals.plays, day.totals.seconds), (1, 90));
}

#[test]
fn a_play_still_going_on_when_history_is_turned_on_again_counts_no_second_twice() {
    let mut day = Day::default();
    folded(&mut day, &session(0, false), at(0), true);
    folded(&mut day, &session(30, false), at(30), false);
    folded(&mut day, &session(60, false), at(60), true);

    assert_eq!((day.totals.plays, day.totals.seconds), (1, 60));
    assert_eq!(
        day.plays.get("ps1").and_then(|play| play.furthest),
        Some(60)
    );
}

#[test]
fn a_reported_play_is_filed_once() {
    let played = Played {
        account: ACCOUNT.to_owned(),
        item: item(),
        started: at(0),
        position: Some(444),
        runtime: Some(888),
        device: "Phone".to_owned(),
    };
    let mut day = Day::default();
    reported(&mut day, &played, true);
    reported(&mut day, &played, true);
    assert_eq!(day.plays.len(), 1);
    assert_eq!(day.totals.plays, 1);
    assert_eq!(day.totals.seconds, 444);
}

#[test]
fn completion_is_finished_from_ninety_percent_and_unknown_without_a_position() {
    assert_eq!(completion(Some(800), Some(888)), Completion::Finished);
    assert_eq!(
        completion(Some(444), Some(888)),
        Completion::Partly { percent: 50 }
    );
    assert_eq!(completion(None, Some(888)), Completion::Unknown);
    assert_eq!(completion(Some(444), None), Completion::Unknown);
    assert_eq!(completion(Some(444), Some(0)), Completion::Unknown);
}

#[test]
fn the_state_follows_the_order_the_contract_gives() {
    let recorder = |unanswered, reporting, done| Recorder {
        unanswered,
        reporting,
        done,
        ..Recorder::default()
    };
    let working = ProofState::Working;
    let kept = PlaybackReporting::Kept;
    assert_eq!(
        state(false, &recorder(true, kept, true), working),
        PlaybackState::Unconfigured
    );
    assert_eq!(
        state(true, &recorder(true, kept, true), working),
        PlaybackState::Degraded
    );
    assert_eq!(
        state(true, &recorder(false, kept, true), ProofState::Unproven),
        PlaybackState::Verifying
    );
    assert_eq!(
        state(
            true,
            &recorder(false, PlaybackReporting::NotKept, true),
            working
        ),
        PlaybackState::ForwardOnly
    );
    assert_eq!(
        state(true, &recorder(false, kept, true), working),
        PlaybackState::Backfilled
    );
    assert_eq!(
        state(true, &recorder(false, kept, false), working),
        PlaybackState::Ingesting
    );
}

/// A machine holding one play of Sintel by [`ACCOUNT`], recorded last.
fn recorded(name: &str) -> (Scratch, Ctx) {
    let (project, ctx) = machine(name);
    let mut day = Day::default();
    folded(&mut day, &session(444, false), at(0), true);
    let on = at(0).day().unwrap_or_else(|| ctx.today());
    record::keep_day(&ctx, on, &day).ok();
    record::keep_recorder(
        &ctx,
        &Recorder {
            listening_since: Some(at(0)),
            recorded: Some(record::recorded_of(
                &session(444, false),
                "ps1".to_owned(),
                at(0),
            )),
            ..Recorder::default()
        },
    )
    .ok();
    (project, ctx)
}

#[test]
fn the_proof_works_where_the_play_read_back_agrees_with_the_server() {
    let (_project, ctx) = recorded("playback-proof-works");
    let recorder = record::recorder(&ctx).unwrap_or_default();
    assert_eq!(
        proving::held(&ctx, &recorder, &[session(474, false)]),
        Came::Working
    );
    let mut other = session(474, false);
    other.account = "someone-else".to_owned();
    assert!(matches!(
        proving::held(&ctx, &recorder, &[other]),
        Came::Unproven { .. }
    ));
}

#[test]
fn the_proof_is_unproven_until_a_play_is_recorded() {
    let (_project, ctx) = machine("playback-proof-none");
    assert!(matches!(
        proving::held(&ctx, &Recorder::default(), &[]),
        Came::Unproven { .. }
    ));
    let lost = Recorder {
        recorded: Some(Recorded {
            session: "gone".to_owned(),
            filed: at(0),
            account: Some(ACCOUNT.to_owned()),
            item: Some("sintel".to_owned()),
        }),
        ..Recorder::default()
    };
    assert!(matches!(
        proving::held(&ctx, &lost, &[]),
        Came::Unproven { .. }
    ));
}

#[test]
fn a_member_reads_their_own_history_and_nobody_else_s() {
    let (_project, ctx) = recorded("playback-own-history");
    let mine = watched(&ctx, ACCOUNT).unwrap_or_else(|_| unreachable!());
    assert_eq!(mine.state, HistoryState::Kept);
    assert_eq!(mine.begins, Some(at(0)));
    assert_eq!(mine.plays.len(), 1);
    let play = mine
        .plays
        .first()
        .cloned()
        .unwrap_or_else(|| unreachable!());
    assert_eq!(play.title, "Sintel");
    assert_eq!(play.completion, Completion::Partly { percent: 50 });
    let theirs = watched(&ctx, "someone-else").unwrap_or_else(|_| unreachable!());
    assert!(theirs.plays.is_empty());
}

#[test]
fn hidden_history_is_answered_to_nobody_and_still_kept_until_shown_again() {
    let (_project, ctx) = recorded("playback-hidden");
    let hid = hidden(&ctx, ACCOUNT, true).unwrap_or_else(|_| unreachable!());
    assert_eq!(hid.state, HistoryState::Hidden);
    assert!(hid.plays.is_empty());
    let shown = hidden(&ctx, ACCOUNT, false).unwrap_or_else(|_| unreachable!());
    assert_eq!(shown.state, HistoryState::Kept);
    assert_eq!(shown.plays.len(), 1);
}

#[test]
fn a_history_lists_the_newest_play_first() {
    let (_project, ctx) = recorded("playback-newest-first");
    let on = at(0).day().unwrap_or_else(|| ctx.today());
    let mut day = record::day(&ctx, on).unwrap_or_default();
    let mut later = session(0, false);
    later.session = "ps2".to_owned();
    later.item.title = "Spring".to_owned();
    folded(&mut day, &later, at(60), true);
    assert!(record::keep_day(&ctx, on, &day).is_ok());
    let titles: Vec<String> = watched(&ctx, ACCOUNT)
        .unwrap_or_else(|_| unreachable!())
        .plays
        .into_iter()
        .map(|play| play.title)
        .collect();
    assert_eq!(titles, ["Spring", "Sintel"]);
}

#[test]
fn hiding_a_hidden_history_again_changes_nothing_and_a_rehearsal_hides_nothing() {
    let (_project, mut ctx) = recorded("playback-hidden-again");
    ctx.dry_run = true;
    let rehearsed = hidden(&ctx, ACCOUNT, true).unwrap_or_else(|_| unreachable!());
    assert_eq!(rehearsed.state, HistoryState::Kept);
    assert!(rehearsed.rehearsed);
    ctx.dry_run = false;
    for _ in 0..2 {
        assert_eq!(
            hidden(&ctx, ACCOUNT, true)
                .map(|history| history.state)
                .ok(),
            Some(HistoryState::Hidden)
        );
    }
}

#[tokio::test]
async fn a_wake_records_each_session_playing_and_proves_the_play_recorded_last() {
    let (_project, ctx) = machine("playback-wake");
    woke(&ctx, &Upstream::default())
        .await
        .unwrap_or_else(|_| unreachable!());
    let recorder = record::recorder(&ctx).unwrap_or_default();
    assert_eq!(recorder.listening_since, Some(ctx.stamp()));
    assert_eq!(recorder.last_heard, Some(ctx.stamp()));
    assert!(!recorder.unanswered);
    assert_eq!(
        record::proved(&ctx).map(|proved| proved.came_to),
        Some(Came::Working)
    );
    let today = record::day(&ctx, ctx.today()).unwrap_or_default();
    assert_eq!(today.totals.plays, 1);
}

#[tokio::test]
async fn a_backfill_files_what_the_server_reported_before_the_recorder_listened_once() {
    let (project, ctx) = machine("playback-backfill");
    let kept = crate::settings::store::recorded(
        &project.join("config").join(crate::config::paths::SETTINGS),
        &[(crate::settings::own::PLAYBACK_KEEP.0, Some("3650"))].into(),
    );
    assert!(kept.is_ok());
    woke(&ctx, &Upstream::default())
        .await
        .unwrap_or_else(|_| unreachable!());
    for _ in 0..2 {
        assert!(!paged(&ctx, &Upstream::default())
            .await
            .unwrap_or_else(|_| unreachable!()));
        record::keep_asked(&ctx, true).unwrap_or_else(|_| unreachable!());
    }
    let recorder = record::recorder(&ctx).unwrap_or_default();
    assert_eq!(recorder.reporting, PlaybackReporting::Kept);
    assert!(recorder.done);
    let reported = recorder.reached.unwrap_or_else(|| unreachable!());
    let day = record::day(&ctx, reported.day().unwrap_or_else(|| ctx.today())).unwrap_or_default();
    assert_eq!(day.totals.plays, 1);
}

mod reaching;
