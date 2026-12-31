use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::upstream::Upstream;

use super::backfill::{paged, reported};
use super::placing::Placed;
use super::record::{self, Day, Play, Recorded, Recorder, Running, Said};
use super::recording::{folded, unheard, woke};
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

/// A session heard `heard` times, each at its second and paused or not, with members' history
/// on or off, as the day it is counted into and how it goes on.
fn heard(hearings: &[(u64, bool, bool)]) -> (Day, Option<Running>) {
    let mut day = Day::default();
    let mut running = None;
    for (second, paused, named) in hearings {
        let session = session(*second, *paused);
        running = Some(folded(&mut day, running, &session, at(*second), *named));
    }
    (day, running)
}

/// The one play `day` keeps under a member.
fn only(day: &Day) -> Option<&Play> {
    match day.plays.values().collect::<Vec<_>>().as_slice() {
        [play] => Some(play),
        _ => None,
    }
}

#[test]
fn a_session_heard_again_is_one_play_counted_the_seconds_between() {
    let (day, _) = heard(&[(0, false, true), (30, false, true), (60, false, true)]);
    assert_eq!((day.totals.plays, day.totals.seconds), (1, 60));
    assert_eq!(day.unnamed, None);
    let play = only(&day);
    assert!(
        play.is_some_and(|play| play.started == at(0)
            && play.furthest == Some(60)
            && play.account == ACCOUNT),
        "{play:?}"
    );
}

#[test]
fn a_wake_slept_through_counts_no_more_than_a_minute() {
    let (day, _) = heard(&[(0, false, true), (3600, false, true)]);
    assert_eq!(day.totals.seconds, 60);
}

#[test]
fn no_time_counts_past_the_first_ten_minutes_of_a_pause() {
    let mut hearings: Vec<_> = (0..=40).map(|wake| (wake * 30, true, true)).collect();
    assert_eq!(heard(&hearings).0.totals.seconds, 600);
    hearings.push((41 * 30, false, true));
    let (day, running) = heard(&hearings);
    assert_eq!(day.totals.seconds, 630);
    assert!(running.is_some_and(|running| running.paused_since.is_none()));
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

/// A file beside the days that is no day's is not read as one, and a day is let go of where
/// there is anywhere it could be kept.
#[test]
fn only_a_days_own_file_is_a_day_and_one_with_nowhere_to_be_is_let_go_of_quietly() {
    let (_project, ctx) = recorded("playback-stray");
    let on = at(0).day().unwrap_or_else(|| ctx.today());
    let kept = record::days(&ctx).unwrap_or_default();
    assert_eq!(kept.len(), 1);
    let days = record::at(&ctx).unwrap_or_default().join("days");
    for stray in ["notes", "notes.txt", "notes.json"] {
        assert!(std::fs::write(days.join(stray), "{}").is_ok());
    }

    assert_eq!(record::days(&ctx).ok(), Some(kept));

    let nowhere = crate::test_support::a_context()
        .settings(Settings::default())
        .build();
    record::forget_day(&nowhere, on);
    assert_eq!(record::days(&nowhere).ok(), Some(Vec::new()));
}

/// What `day` writes to its file.
fn written(day: &Day) -> String {
    serde_json::to_string(day).unwrap_or_default()
}

#[test]
fn a_play_heard_while_history_is_off_is_in_the_totals_alone() {
    let (day, running) = heard(&[(0, false, false), (30, true, false)]);
    assert_eq!((day.totals.plays, day.totals.seconds), (1, 30));
    assert!(day.plays.is_empty());
    assert_eq!(day.unnamed, Some(record::day_of(at(0))));
    assert_eq!(
        running,
        Some(Running {
            counted: record::day_of(at(0)),
            heard: at(30),
            paused_since: Some(at(30)),
            runtime: Some(888),
            row: None,
        })
    );
    let written = written(&day);
    for said in ["ps1", "sintel", ACCOUNT, "888"] {
        assert!(!written.contains(said), "{said}: {written}");
    }
}

#[test]
fn a_play_going_on_after_history_is_turned_off_is_left_as_it_was_kept_and_counted_once() {
    let (before, _) = heard(&[(0, false, true), (30, false, true)]);
    let (day, running) = heard(&[
        (0, false, true),
        (30, false, true),
        (60, false, false),
        (90, false, false),
    ]);

    assert_eq!(day.plays, before.plays);
    assert!(running.is_some_and(|running| running.row.is_none()));
    assert_eq!((day.totals.plays, day.totals.seconds), (1, 90));
    assert!(!written(&day).contains("ps1"));
}

#[test]
fn a_play_kept_under_nobody_stays_so_once_history_is_on_and_counts_no_second_twice() {
    let (day, _) = heard(&[(0, false, false), (30, false, true), (60, false, true)]);
    assert!(day.plays.is_empty());
    assert_eq!((day.totals.plays, day.totals.seconds), (1, 60));

    let (day, _) = heard(&[(0, false, true), (30, false, false), (60, false, true)]);
    assert_eq!(only(&day).and_then(|play| play.furthest), Some(0));
    assert_eq!((day.totals.plays, day.totals.seconds), (1, 60));
}

/// A play the server reported, started at that second.
fn a_report(second: u64) -> Played {
    Played {
        account: ACCOUNT.to_owned(),
        item: item(),
        started: at(second),
        position: Some(444),
        runtime: Some(888),
        device: "Phone".to_owned(),
    }
}

#[test]
fn a_reported_play_is_counted_once_and_no_row_says_what_it_was_of() {
    let plays = [a_report(0), a_report(0), a_report(5)];
    let plays: Vec<&Played> = plays.iter().collect();
    for named in [true, false] {
        let mut day = Day::default();
        let placed: Placed = [("sintel".to_owned(), 45_745)].into();
        reported(&mut day, &plays, &|_| named, &placed);
        reported(&mut day, &plays, &|_| named, &placed);
        assert!(day
            .plays
            .values()
            .all(|play| play.reference == Some(45_745)));
        assert_eq!((day.totals.plays, day.totals.seconds), (3, 3 * 444));
        assert_eq!(day.plays.len(), if named { 3 } else { 0 });
        assert!(day.plays.keys().all(|row| !row.contains("sintel")));
        assert_eq!(day.unnamed.is_some(), !named);
        assert_eq!(written(&day).contains("sintel"), named);
    }
}

#[test]
fn a_day_written_with_plays_that_name_nobody_reads_as_its_totals_and_no_row_names_a_play() {
    let named = serde_json::json!({
        "started": at(0), "heard": at(30), "account": ACCOUNT, "item": item(),
        "furthest": 30, "runtime": 888, "paused_since": at(30), "seconds": 30,
    });
    let unnamed = serde_json::json!({ "started": at(0), "heard": at(90), "seconds": 60 });
    let day = serde_json::json!({
        "plays": {
            "ps1": named,
            "unnamed:ps1": unnamed,
            format!("reported:{}:sintel", at(0).seconds()): unnamed,
        },
        "totals": { "plays": 3, "seconds": 150 },
    });
    let read: Day = serde_json::from_value(day).unwrap_or_default();
    assert_eq!(read.totals.plays, 3);
    assert_eq!(only(&read).map(|play| play.heard), Some(at(30)));
    assert_eq!(read.unnamed, Some(record::day_of(at(90))));
    let written = written(&read.without(&|_| true).0);
    assert!(
        !written.contains("sintel") && !written.contains("ps1"),
        "{written}"
    );
}

/// A play that does not say when it was heard could have been heard at any time, so its day is
/// one that cannot be read rather than one without it.
#[test]
fn a_day_with_a_play_that_does_not_say_when_it_was_heard_is_not_read_as_whole() {
    for broken in [serde_json::json!(7), serde_json::json!({ "seconds": 60 })] {
        let day = serde_json::json!({
            "plays": { "ps1": broken }, "totals": { "plays": 1, "seconds": 60 },
        });
        assert!(serde_json::from_value::<Day>(day).is_err());
    }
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
    let running = folded(&mut day, None, &session(444, false), at(0), true);
    let on = at(0).day().unwrap_or_else(|| ctx.today());
    record::keep_day(&ctx, on, &day).ok();
    record::keep_recorder(
        &ctx,
        &Recorder {
            listening_since: Some(at(0)),
            recorded: Some(last(&running.row.unwrap_or_default())),
            ..Recorder::default()
        },
    )
    .ok();
    (project, ctx)
}

/// The play kept under `row` as the one recorded last.
fn last(row: &str) -> Recorded {
    Recorded {
        counted: record::day_of(at(0)),
        named: Some(Said {
            session: "ps1".to_owned(),
            row: row.to_owned(),
            account: ACCOUNT.to_owned(),
            item: "sintel".to_owned(),
        }),
    }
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
        recorded: Some(last("gone")),
        ..Recorder::default()
    };
    assert!(matches!(
        proving::held(&ctx, &lost, &[]),
        Came::Unproven { .. }
    ));
}

#[test]
fn a_play_kept_under_nobody_is_proved_by_the_totals_it_was_counted_into() {
    let (_project, ctx) = machine("playback-proof-unnamed");
    let recorder = Recorder {
        recorded: Some(Recorded {
            counted: record::day_of(at(0)),
            named: None,
        }),
        ..Recorder::default()
    };
    assert!(matches!(
        proving::held(&ctx, &recorder, &[]),
        Came::Unproven { .. }
    ));
    let (day, _) = heard(&[(0, false, false)]);
    let on = at(0).day().unwrap_or_else(|| ctx.today());
    assert!(record::keep_day(&ctx, on, &day).is_ok());
    assert_eq!(proving::held(&ctx, &recorder, &[]), Came::Working);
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
    folded(&mut day, None, &later, at(60), true);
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
