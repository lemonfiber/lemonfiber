//! What a refresh says of a service while Compose is bringing it up or down, and how often
//! it says that a service is back.

use std::collections::BTreeSet;

use super::*;
use crate::alert::{Alert, Moment};
use crate::app::at_work::lock;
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

/// Compose at work on the stack of `ctx`, until this is dropped.
fn working(ctx: &Ctx) -> Hold {
    ctx.settings
        .env_file
        .as_deref()
        .and_then(|env| Hold::shared(&lock(env)))
        .unwrap_or_else(|| unreachable!("the lock was not taken"))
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
async fn a_container_created_and_not_started_is_starting_only_while_compose_is_at_work() {
    let ctx = machine("at-work-created", library(Lifecycle::Created));
    let held = working(&ctx);
    let during = gather(&ctx, None).await;
    assert!(stopped(&during).is_empty(), "{:?}", during.alerts);
    assert_eq!(states(&during), BTreeSet::from([State::Starting]));

    drop(held);
    let after = gather(&ctx, Some(&during)).await;
    assert_eq!(stopped(&after), [Moment::Onset]);
    assert_eq!(states(&after), BTreeSet::from([State::Failed]));
}

#[tokio::test]
async fn a_container_stopped_while_compose_is_at_work_is_said_once_that_work_is_done() {
    let ctx = machine("at-work-stopped", library(Lifecycle::Exited).exiting(137));
    let held = working(&ctx);
    let during = gather(&ctx, None).await;
    assert!(stopped(&during).is_empty(), "{:?}", during.alerts);

    drop(held);
    let after = gather(&ctx, Some(&during)).await;
    assert_eq!(stopped(&after), [Moment::Onset]);
}

#[tokio::test]
async fn a_service_on_its_way_back_is_not_said_to_be_back_before_it_runs() {
    let ctx = machine("at-work-standing", library(Lifecycle::Exited).exiting(1));
    let broke = gather(&ctx, None).await;
    let held = working(&ctx);

    let during = gather(&now(&ctx, library(Lifecycle::Created)), Some(&broke)).await;
    assert_eq!(stopped(&during), [Moment::Onset]);

    let runs = gather(&now(&ctx, library(Lifecycle::Running)), Some(&during)).await;
    assert_eq!(stopped(&runs), [Moment::Resolved, Moment::Onset]);
    drop(held);
}

#[tokio::test]
async fn a_status_asked_while_compose_is_at_work_reads_a_created_container_as_starting() {
    let ctx = machine("at-work-status", library(Lifecycle::Created));
    let read = |report: crate::model::StatusReport| -> BTreeSet<State> {
        report
            .services
            .iter()
            .filter(|service| LIBRARY.contains(&service.id.as_str()))
            .map(|service| service.state)
            .collect()
    };
    let held = working(&ctx);
    let during = Box::pin(crate::app::engine::status(&ctx, &[])).await;
    assert_eq!(
        during.map(read).ok(),
        Some(BTreeSet::from([State::Starting]))
    );

    drop(held);
    let after = Box::pin(crate::app::engine::status(&ctx, &[])).await;
    assert_eq!(after.map(read).ok(), Some(BTreeSet::from([State::Failed])));
}
