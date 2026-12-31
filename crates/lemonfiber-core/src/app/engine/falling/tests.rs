use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::{over, Watch, BETWEEN, STEADY};
use crate::app::engine::settling::LONGEST;
use crate::app::engine::tests::sweeping::{machine_running, started};
use crate::docker::{Criticality, Service, State};
use crate::model::{Down, Fell};
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::a_context;
use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::support::{spoke, Question, Reporting, Scripted};

/// Where the watch stands after a fall and then each of `read`, a number of seconds apart.
fn after(read: &[(u64, State)]) -> Watch {
    let began = SystemTime::UNIX_EPOCH;
    let first = Watch::Fallen(began).seen(State::CrashLooping, began);
    read.iter().fold(first, |watch, (seconds, state)| {
        watch.seen(*state, began + Duration::from_secs(*seconds))
    })
}

/// **A service that restarts once and stays up is not down**: its own check says so, or it
/// runs on for a while where it has none.
#[test]
fn one_fall_is_not_a_service_that_keeps_falling() {
    let steady = STEADY.as_secs();

    assert_eq!(
        after(&[(1, State::Starting), (90, State::Healthy)]),
        Watch::Stayed
    );
    assert!(!after(&[(1, State::Starting), (90, State::Starting)]).over());
    assert!(!after(&[(1, State::Running), (steady, State::Running)]).over());
    assert_eq!(
        after(&[(1, State::Running), (1 + steady, State::Running)]),
        Watch::Stayed
    );
    assert_eq!(after(&[(90, State::Healthy)]).fell(), None);
}

/// **One that falls again is down**, and so is one nothing starts again.
#[test]
fn a_second_fall_and_one_nothing_ends_are_a_service_that_is_down() {
    let between = BETWEEN.as_secs();

    assert_eq!(
        after(&[(1, State::Starting), (3, State::CrashLooping)]),
        Watch::Down(Fell::KeepsRestarting)
    );
    assert!(!after(&[(between - 1, State::CrashLooping)]).over());
    assert_eq!(
        after(&[(between, State::CrashLooping)]),
        Watch::Down(Fell::KeepsRestarting)
    );
    assert_eq!(after(&[(1, State::Failed)]), Watch::Down(Fell::Stopped));
    assert_eq!(
        after(&[(1, State::Failed), (2, State::Healthy)]),
        Watch::Down(Fell::Stopped)
    );
}

/// What starting the indexer's form names as down where the engine reports its services in
/// this state.
async fn named(name: &str, lifecycle: Lifecycle, health: Health) -> Option<Vec<(String, Fell)>> {
    let services = ["prowlarr", "flaresolverr", "nzbhydra2", "trackarr", "caddy"];
    let (_dir, ctx) = machine_running(
        name,
        &Networked::holding(&[]),
        Arc::new(Scripted(Ok(spoke("")))),
        Reporting::holding(&services, lifecycle, health),
    );
    started(&ctx).await.map(|report| {
        report
            .down
            .into_iter()
            .map(|one| (one.service, one.how))
            .collect()
    })
}

/// **A start names each service it brought up that has not stayed up when its wait ends**, and
/// none where all are up.
#[tokio::test]
async fn a_start_names_what_did_not_stay_up() {
    let down = named("falling", Lifecycle::Restarting, Health::None).await;
    let up = named("standing", Lifecycle::Running, Health::Healthy).await;

    assert!(
        down.as_ref()
            .is_some_and(|down| down.contains(&("prowlarr".to_owned(), Fell::Undecided))),
        "{down:?}"
    );
    assert_eq!(up, Some(Vec::new()));
}

/// A service of this id, restarting.
fn restarting(id: &str) -> Service {
    Service {
        id: id.to_owned(),
        name: format!("The {id}"),
        describes: String::new(),
        profile: "library".to_owned(),
        forms: Vec::new(),
        state: State::CrashLooping,
        criticality: Criticality::Core,
        depends_on: Vec::new(),
        exit: None,
        own: None,
    }
}

/// What a start that `started` one of the server and the reader, both restarting as it
/// settled, says is down where `engine` answers from then on, watching for a minute.
async fn watched(engine: Reporting, started: &str) -> Vec<Down> {
    let mut ctx = a_context()
        .engine(Arc::new(engine))
        .build()
        .with_patience(Duration::from_secs(60));
    ctx.seams.clock = lemonfiber_fixtures::ports::Following::started();
    let manifest = lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK)
        .unwrap_or_else(|why| unreachable!("the shipped stack is read: {why:?}"));
    let settled = vec![restarting("server"), restarting("reader")];
    let (_, down) = over(
        &ctx,
        &manifest,
        (&[], &[], &[]),
        (settled, |id: &str| id == started),
    )
    .await;
    down
}

/// **An engine that stops answering leaves the watch where it stood**: nothing says the
/// service stayed up, and nothing says it fell again.
#[tokio::test(start_paused = true)]
async fn an_engine_that_does_not_answer_leaves_the_watch_standing() {
    let down = watched(Reporting::absent(), "server").await;

    assert_eq!(
        down.iter()
            .map(|one| (one.service.as_str(), one.how))
            .collect::<Vec<_>>(),
        [("server", Fell::Undecided)]
    );
}

/// **A service this start did not start is never named**, however it stands.
#[tokio::test(start_paused = true)]
async fn a_service_the_start_did_not_start_is_not_named() {
    for (started, named) in [("reader", vec!["reader"]), ("proxy", Vec::new())] {
        let down = watched(Reporting::absent(), started).await;
        let found: Vec<&str> = down.iter().map(|one| one.service.as_str()).collect();
        assert_eq!(found, named, "{started}");
    }
}

/// A line a service wrote is said no longer than the most that is said of one.
#[tokio::test(start_paused = true)]
async fn a_long_line_is_cut() {
    let line = "x".repeat(LONGEST * 4);
    let engine = Reporting::holding(&[], Lifecycle::Running, Health::None)
        .saying("server", &line)
        .refusing(&[Question::List]);

    let down = watched(engine, "server").await;

    let said: Vec<usize> = down
        .iter()
        .flat_map(|one| one.said.iter().map(|line| line.chars().count()))
        .collect();
    assert_eq!(said, [LONGEST]);
}
