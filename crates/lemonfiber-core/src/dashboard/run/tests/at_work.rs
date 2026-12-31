//! What a refresh says of a service while a command is bringing it up or down, and how often
//! it says that a service is back.

use std::collections::BTreeSet;

use super::*;
use crate::alert::{Alert, Moment};
use crate::app::at_work::{ending, making, over};
use crate::config::held::Hold;
use crate::dashboard::Snapshot;
use crate::docker::State;

/// A machine whose library stands as `engine` says, its records in a directory of its own.
fn machine(name: &str, engine: Reporting) -> Ctx {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(name);
    let settings = Settings {
        data_root: Some(PathBuf::from("/srv/media")),
        env_file: Some(scratch.path().join(".env")),
        ..Settings::default()
    };
    a_context()
        .holding(scratch)
        .engine(Arc::new(engine))
        .settings(settings)
        .build()
        .with_patience(Duration::ZERO)
}

fn library(lifecycle: Lifecycle) -> Reporting {
    Reporting::holding(&LIBRARY, lifecycle, Health::None)
}

/// The same machine with its library standing as `engine` says now.
fn now(ctx: &Ctx, engine: Reporting) -> Ctx {
    let mut ctx = ctx.clone();
    ctx.seams.engine = Arc::new(engine);
    ctx
}

/// The settings file of `ctx`.
fn env(ctx: &Ctx) -> PathBuf {
    ctx.settings.env_file.clone().unwrap_or_default()
}

/// A command making containers beside `ctx`, until this is dropped.
fn starting(ctx: &Ctx) -> Hold {
    Hold::shared(&making(&env(ctx))).unwrap_or_else(|| unreachable!("the lock was not taken"))
}

/// A command ending the containers of each service of `ctx`'s library but `left`.
fn stopping_all_but(ctx: &Ctx, left: &str) -> Vec<Hold> {
    LIBRARY
        .iter()
        .filter(|service| **service != left)
        .filter_map(|service| Hold::shared(&ending(&env(ctx), service)))
        .collect()
}

/// Which way each alert about a stopped service went, newest first.
fn stopped(snapshot: &Snapshot) -> Vec<Moment> {
    let about = |alert: &&Alert| alert.kind == "service.stopped";
    snapshot
        .alerts
        .iter()
        .filter(about)
        .map(|alert| alert.moment)
        .collect()
}

/// Each way the library's services read, once.
fn states(snapshot: &Snapshot) -> BTreeSet<State> {
    let Panel::Ready(services) = &snapshot.services else {
        return BTreeSet::new();
    };
    services
        .iter()
        .filter(|service| LIBRARY.contains(&service.id.as_str()))
        .map(|service| service.state)
        .collect()
}

#[tokio::test]
async fn a_service_that_is_back_is_said_to_be_back_once() {
    let ctx = machine("at-work-back", library(Lifecycle::Exited).exiting(1));
    let mut last = gather(&ctx, None).await;
    assert_eq!(stopped(&last), [Moment::Onset]);

    let back = now(&ctx, library(Lifecycle::Running));
    for refresh in 0..4 {
        last = gather(&back, Some(&last)).await;
        assert_eq!(
            stopped(&last),
            [Moment::Resolved, Moment::Onset],
            "refresh {refresh}"
        );
    }

    last = gather(&ctx, Some(&last)).await;
    assert_eq!(
        stopped(&last),
        [Moment::Onset, Moment::Resolved, Moment::Onset],
        "the next time it stops is said"
    );
}

#[tokio::test]
async fn a_container_created_and_not_started_is_starting_only_while_one_is_made() {
    let ctx = machine("at-work-created", library(Lifecycle::Created));
    let held = starting(&ctx);
    let during = gather(&ctx, None).await;
    assert!(stopped(&during).is_empty(), "{:?}", during.alerts);
    assert_eq!(states(&during), BTreeSet::from([State::Starting]));

    drop(held);
    let after = gather(&ctx, Some(&during)).await;
    assert_eq!(stopped(&after), [Moment::Onset]);
    assert_eq!(states(&after), BTreeSet::from([State::Failed]));
}

#[tokio::test]
async fn a_service_that_fell_over_during_a_start_is_said_at_once() {
    let ctx = machine("at-work-fell", library(Lifecycle::Exited).exiting(1));
    let _held = starting(&ctx);
    let during = gather(&ctx, None).await;
    assert_eq!(stopped(&during), [Moment::Onset]);
    assert_eq!(states(&during), BTreeSet::from([State::Failed]));
}

#[tokio::test]
async fn only_what_a_stop_or_restart_names_is_not_said_to_have_fallen_over_until_it_is_done() {
    let ctx = machine("at-work-stopped", library(Lifecycle::Exited).exiting(137));
    let held = stopping_all_but(&ctx, "seerr");
    assert_eq!(held.len(), LIBRARY.len() - 1);
    let said = |snapshot: &Snapshot| -> BTreeSet<String> {
        snapshot
            .alerts
            .iter()
            .filter(|alert| alert.kind == "service.stopped")
            .flat_map(|alert| alert.affected.clone())
            .collect()
    };
    let during = gather(&ctx, None).await;
    assert_eq!(said(&during), BTreeSet::from(["service.seerr".to_owned()]));

    drop(held);
    let after = gather(&ctx, Some(&during)).await;
    assert!(
        said(&after).contains("service.jellyfin"),
        "{:?}",
        after.alerts
    );
}

/// Where the process that is killed is told the settings file it starts beside.
const STARTING: &str = "LEMONFIBER_TEST_STARTING_BESIDE";

/// What it says once its start runs.
const RUNS: &str = "the start runs";

/// A command that says it runs and never ends.
struct Endless;

#[async_trait::async_trait]
impl crate::ports::process::Runner for Endless {
    async fn run(
        &self,
        _argv: &[String],
    ) -> Result<crate::ports::process::Output, crate::ports::process::Failure> {
        println!("{RUNS}");
        std::future::pending().await
    }
}

#[tokio::test]
async fn starts_and_never_ends_where_another_test_asks() {
    let Some(env) = std::env::var_os(STARTING) else {
        return;
    };
    let up = ["docker", "compose", "up"].map(str::to_owned);
    let runner = over(Arc::new(Endless), Some(std::path::Path::new(&env)));
    let _ = runner.run(&up).await;
}

/// A run killed in the middle of a start holds nothing back afterwards.
#[tokio::test]
async fn a_start_that_was_killed_silences_nothing() {
    use std::io::BufRead as _;
    use std::process::{Command, Stdio};
    let ctx = machine("at-work-killed", library(Lifecycle::Created));
    let Ok(mut killed) = std::env::current_exe().and_then(|exe| {
        Command::new(exe)
            .args([
                "--exact",
                "dashboard::run::tests::at_work::starts_and_never_ends_where_another_test_asks",
                "--nocapture",
            ])
            .env(STARTING, env(&ctx))
            .stdout(Stdio::piped())
            .spawn()
    }) else {
        unreachable!("the test binary runs one of its own tests");
    };
    let runs = killed.stdout.take().map(|said| {
        std::io::BufReader::new(said)
            .lines()
            .map_while(Result::ok)
            .any(|line| line.contains(RUNS))
    });
    assert_eq!(runs, Some(true));
    let during = gather(&ctx, None).await;
    assert!(stopped(&during).is_empty(), "{:?}", during.alerts);

    assert!(killed.kill().is_ok());
    assert!(killed.wait().is_ok_and(|ended| !ended.success()));
    assert!(making(&env(&ctx)).exists());
    let after = gather(&ctx, Some(&during)).await;
    assert_eq!(stopped(&after), [Moment::Onset]);
    let fell = now(&ctx, library(Lifecycle::Exited).exiting(1));
    let after = gather(&fell, Some(&after)).await;
    assert_eq!(states(&after), BTreeSet::from([State::Failed]));
}

#[tokio::test]
async fn a_service_on_its_way_back_is_not_said_to_be_back_before_it_runs() {
    let ctx = machine("at-work-standing", library(Lifecycle::Exited).exiting(1));
    let broke = gather(&ctx, None).await;
    let held = starting(&ctx);

    let during = gather(&now(&ctx, library(Lifecycle::Created)), Some(&broke)).await;
    assert_eq!(stopped(&during), [Moment::Onset]);

    let runs = gather(&now(&ctx, library(Lifecycle::Running)), Some(&during)).await;
    assert_eq!(stopped(&runs), [Moment::Resolved, Moment::Onset]);
    drop(held);
}

#[tokio::test]
async fn a_status_asked_during_a_start_reads_a_created_container_as_starting() {
    let ctx = machine("at-work-status", library(Lifecycle::Created));
    let read = |report: crate::model::StatusReport| -> BTreeSet<State> {
        report
            .services
            .iter()
            .filter(|service| LIBRARY.contains(&service.id.as_str()))
            .map(|service| service.state)
            .collect()
    };
    let held = starting(&ctx);
    let during = Box::pin(crate::app::engine::status(&ctx, &[])).await;
    assert_eq!(
        during.map(read).ok(),
        Some(BTreeSet::from([State::Starting]))
    );

    drop(held);
    let after = Box::pin(crate::app::engine::status(&ctx, &[])).await;
    assert_eq!(after.map(read).ok(), Some(BTreeSet::from([State::Failed])));
}
