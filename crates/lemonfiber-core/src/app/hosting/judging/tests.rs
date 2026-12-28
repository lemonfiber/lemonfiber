use std::sync::Arc;

use lemonfiber_fixtures::machine::{Booted, Woken};
use lemonfiber_fixtures::ports::Stopped;
use lemonfiber_fixtures::scratch::Scratch;

use super::{judged, Judged};
use crate::app::watcher::covering::{EXPIRING, METRICS};
use crate::app::{Ctx, Hostable};
use crate::instant::Instant;
use crate::model::WakesState;
use crate::test_support::{a_context, Holds as _};

/// The moment of each reading below.
const NOW: u64 = 1_800_000_000;

/// How long the metrics job may be silent.
const ALLOWED: u64 = METRICS.every_s + METRICS.slack_s;

/// A machine reading `NOW`, whose metrics job keeps `record`, awake for `awake` and away
/// for `away`.
fn machine(named: &str, record: &str, awake: Option<u64>, away: Result<u64, String>) -> Ctx {
    let scratch = Scratch::named(&format!("judging-{named}"));
    let wakes = scratch.join(crate::config::paths::WAKES);
    let _ = std::fs::create_dir_all(&wakes);
    if !record.is_empty() {
        assert!(std::fs::write(wakes.join("metrics.json"), record).is_ok());
    }
    let mut ctx = a_context().build().with_started(Arc::new(Woken {
        at: Some(1),
        awake,
        away,
    }));
    ctx.seams.clock = Stopped::at(NOW);
    ctx.settings.env_file = Some(scratch.join(".env"));
    ctx.holding(scratch)
}

/// What the metrics job of that machine comes to.
async fn metrics(
    named: &str,
    record: &str,
    awake: Option<u64>,
    away: Result<u64, String>,
) -> Judged {
    let ctx = machine(named, record, awake, away);
    judged(&ctx, Hostable::Metrics)
        .await
        .unwrap_or_else(|| unreachable!("metrics wakes on a rhythm"))
}

/// A record of a run begun at `started` that completed a wake at `completed`, each with how
/// long the machine had been awake where it is given.
fn record(started: (u64, Option<u64>), completed: (u64, Option<u64>)) -> String {
    let moment = |(at, awake): (u64, Option<u64>)| {
        awake.map_or_else(
            || format!("{{\"at\":{at}}}"),
            |awake| format!("{{\"at\":{at},\"awake\":{awake}}}"),
        )
    };
    format!(
        "{{\"started\":{},\"completed\":{}}}",
        moment(started),
        moment(completed)
    )
}

/// Why nothing may ask.
fn unasked() -> Result<u64, String> {
    Err("nothing had to ask".to_owned())
}

#[tokio::test]
async fn a_machine_that_says_nothing_of_its_sleep_leaves_a_silent_job_not_known() {
    let kept = record((NOW - 90_000, None), (NOW - ALLOWED - 1, None));
    let ctx = machine("says-nothing", &kept, None, unasked()).with_started(Arc::new(Booted {
        at: Some(1),
        power: None,
    }));
    let found = judged(&ctx, Hostable::Metrics)
        .await
        .unwrap_or_else(|| unreachable!("metrics wakes on a rhythm"));
    assert_eq!(found.wakes.state, WakesState::Unknown);
    assert_eq!(
        found.unknown.as_deref(),
        Some("this machine does not say how long it was asleep")
    );
}

#[tokio::test]
async fn a_job_is_late_once_its_rhythm_and_grace_have_passed_and_not_before() {
    for (named, ago, state) in [
        ("at-the-edge", ALLOWED, WakesState::OnTime),
        ("past-it", ALLOWED + 1, WakesState::Late),
    ] {
        let kept = record(
            (NOW - 90_000, Some(10_000)),
            (NOW - ago, Some(100_000 - ago)),
        );
        let found = metrics(named, &kept, Some(100_000), unasked()).await;
        assert_eq!(found.wakes.state, state, "{named}");
        assert_eq!(found.unknown, None);
        assert_eq!(
            found.wakes.last_completed.map(Instant::seconds),
            Some(NOW - ago)
        );
        assert_eq!(
            found.wakes.started.map(Instant::seconds),
            Some(NOW - 90_000)
        );
        assert_eq!(found.wakes.every_s, METRICS.every_s);
        assert_eq!(found.wakes.grace_s, METRICS.slack_s);
    }
}

#[tokio::test]
async fn a_job_just_started_or_just_started_again_is_not_late() {
    let kept = record((NOW - 5, Some(20)), (NOW - 90_000, None));
    let found = metrics("restarted", &kept, Some(25), unasked()).await;
    assert_eq!(found.wakes.state, WakesState::OnTime);
}

#[tokio::test]
async fn time_the_machine_slept_through_is_not_time_a_job_missed() {
    let kept = record((NOW - 90_000, Some(500)), (NOW - 40_000, Some(1_000)));
    let slept = metrics("slept", &kept, Some(1_020), unasked()).await;
    assert_eq!(slept.wakes.state, WakesState::OnTime);

    let hung = metrics("hung", &kept, Some(1_001 + ALLOWED), unasked()).await;
    assert_eq!(hung.wakes.state, WakesState::Late);
}

#[tokio::test]
async fn a_machine_that_restarted_since_has_been_awake_for_what_it_says_now() {
    let kept = record((NOW - 90_000, Some(500)), (NOW - 40_000, Some(50_000)));
    for (named, awake, state) in [
        ("just-booted", 20, WakesState::OnTime),
        ("long-booted", ALLOWED + 1, WakesState::Late),
    ] {
        let found = metrics(named, &kept, Some(awake), unasked()).await;
        assert_eq!(found.wakes.state, state, "{named}");
    }
}

#[tokio::test]
async fn a_machine_that_only_says_how_long_it_was_away_is_asked_that() {
    let kept = record((NOW - 90_000, None), (NOW - 40_000, None));
    for (named, away, state) in [
        ("away", 40_000 - ALLOWED, WakesState::OnTime),
        ("there", 40_000 - ALLOWED - 1, WakesState::Late),
    ] {
        let found = metrics(named, &kept, None, Ok(away)).await;
        assert_eq!(found.wakes.state, state, "{named}");
    }
    let unsaid = metrics("unsaid", &kept, None, Err("its log is shut".to_owned())).await;
    assert_eq!(unsaid.wakes.state, WakesState::Unknown);
    assert_eq!(unsaid.unknown.as_deref(), Some("its log is shut"));
}

#[tokio::test]
async fn a_clock_set_to_another_time_is_never_a_late_job() {
    let ahead = record((NOW + 5_000, Some(500)), (NOW + 5_030, Some(530)));
    let back = metrics("set-back", &ahead, Some(560), unasked()).await;
    assert_eq!(back.wakes.state, WakesState::OnTime);

    let untold = record((NOW + 5_000, None), (NOW + 5_030, None));
    let back = metrics("set-back-untold", &untold, None, Ok(0)).await;
    assert_eq!(back.wakes.state, WakesState::Unknown);

    let behind = record((1_000, Some(500)), (1_030, Some(530)));
    let forward = metrics("set-forward", &behind, Some(560), unasked()).await;
    assert_eq!(forward.wakes.state, WakesState::OnTime);
}

#[tokio::test]
async fn a_record_that_is_missing_or_cannot_be_read_is_not_known_and_never_late() {
    for (named, kept) in [
        ("missing", ""),
        ("empty", "{}"),
        ("cut-short", "{\"started\":{\"at\":17"),
    ] {
        let found = metrics(named, kept, Some(1_000_000), Ok(0)).await;
        assert_eq!(found.wakes.state, WakesState::Unknown, "{named}");
        assert!(found.unknown.is_some(), "{named}");
        assert_eq!(found.wakes.last_completed, None);
    }
}

#[tokio::test]
async fn why_the_last_wake_came_to_nothing_is_answered_beside_it() {
    let kept = format!(
        "{{\"started\":{{\"at\":{NOW}}},\"missed\":{{\"at\":{NOW},\"why\":\"It was full.\"}}}}"
    );
    let found = metrics("missed", &kept, None, unasked()).await;
    assert_eq!(
        found.wakes.missed.map(|one| (one.at.seconds(), one.why)),
        Some((NOW, "It was full.".to_owned()))
    );
}

#[tokio::test]
async fn only_what_wakes_on_a_rhythm_is_judged_and_an_hourly_job_has_an_hour_of_grace() {
    let ctx = machine("others", "", None, unasked());
    assert!(judged(&ctx, Hostable::Boot).await.is_none());
    let expiring = judged(&ctx, Hostable::Expiring).await;
    assert_eq!(
        expiring.map(|one| (one.wakes.every_s, one.wakes.grace_s)),
        Some((EXPIRING.every_s, 3_600))
    );
}
