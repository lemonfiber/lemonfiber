use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::{Watch, BETWEEN, STEADY};
use crate::app::engine::tests::sweeping::{machine_running, started};
use crate::docker::State;
use crate::ports::docker::{Health, Lifecycle};
use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::support::{spoke, Reporting, Scripted};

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
}

/// **One that falls again is down**, and so is one nothing starts again.
#[test]
fn a_second_fall_and_one_nothing_ends_are_a_service_that_is_down() {
    let between = BETWEEN.as_secs();

    assert_eq!(
        after(&[(1, State::Starting), (3, State::CrashLooping)]),
        Watch::Down
    );
    assert!(!after(&[(between - 1, State::CrashLooping)]).over());
    assert_eq!(after(&[(between, State::CrashLooping)]), Watch::Down);
    assert_eq!(after(&[(1, State::Failed)]), Watch::Down);
    assert_eq!(
        after(&[(1, State::Failed), (2, State::Healthy)]),
        Watch::Down
    );
}

/// What starting the indexer's form names as down where the engine reports its services in
/// this state.
async fn named(name: &str, lifecycle: Lifecycle, health: Health) -> Option<Vec<(String, bool)>> {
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
            .map(|one| (one.service, one.restarting))
            .collect()
    })
}

/// **A start names each service it brought up that keeps restarting**, and none where all
/// are up.
#[tokio::test]
async fn a_start_names_what_did_not_stay_up() {
    let down = named("falling", Lifecycle::Restarting, Health::None).await;
    let up = named("standing", Lifecycle::Running, Health::Healthy).await;

    assert!(
        down.as_ref()
            .is_some_and(|down| down.contains(&("prowlarr".to_owned(), true))),
        "{down:?}"
    );
    assert_eq!(up, Some(Vec::new()));
}
