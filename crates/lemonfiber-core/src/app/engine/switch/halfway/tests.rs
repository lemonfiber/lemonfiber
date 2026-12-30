use std::collections::BTreeSet;

use super::{failed, said};
use crate::model::{SwitchHalf, Switched};

/// `services` as a report names them.
fn named(services: &[&str]) -> Vec<String> {
    services.iter().map(|one| (*one).to_owned()).collect()
}

/// A switch that would stop two services, start two and keep one.
fn planned() -> Switched {
    Switched {
        stopped: named(&["client", "tunnel"]),
        started: named(&["reader", "indexer"]),
        kept: named(&["player"]),
        ..Switched::default()
    }
}

/// `services` as what runs.
fn running(services: &[&str]) -> BTreeSet<String> {
    named(services).into_iter().collect()
}

#[test]
fn a_stop_that_failed_names_what_is_down_what_still_runs_and_that_nothing_was_started() {
    let left = failed(
        planned(),
        SwitchHalf::Stop,
        Some(&running(&["tunnel", "player"])),
    );

    assert_eq!(left.failed, Some(SwitchHalf::Stop));
    assert_eq!(left.stopped, ["client"]);
    assert_eq!(left.still_running, ["tunnel"]);
    assert!(left.started.is_empty() && left.unread.is_empty());
    assert_eq!(left.not_started, ["reader", "indexer"]);
    assert_eq!(left.kept, ["player"]);
}

#[test]
fn a_start_that_failed_names_what_came_up_what_did_not_and_all_it_had_stopped() {
    let left = failed(
        planned(),
        SwitchHalf::Start,
        Some(&running(&["indexer", "player"])),
    );

    assert_eq!(left.failed, Some(SwitchHalf::Start));
    assert_eq!(left.stopped, ["client", "tunnel"]);
    assert_eq!(left.started, ["indexer"]);
    assert_eq!(left.not_started, ["reader"]);
    assert!(left.still_running.is_empty() && left.unread.is_empty());
}

#[test]
fn what_the_engine_will_not_say_is_named_as_unread_and_as_nothing_else() {
    let stop = failed(planned(), SwitchHalf::Stop, None);
    assert_eq!(stop.unread, ["client", "tunnel"]);
    assert!(stop.stopped.is_empty() && stop.still_running.is_empty());
    assert_eq!(stop.not_started, ["reader", "indexer"]);

    let start = failed(planned(), SwitchHalf::Start, None);
    assert_eq!(start.unread, ["reader", "indexer"]);
    assert!(start.started.is_empty() && start.not_started.is_empty());
    assert_eq!(start.stopped, ["client", "tunnel"]);
}

/// What a switch that ended without a report moved is said in sentences, and each service in
/// one of them alone.
#[test]
fn what_a_switch_had_moved_when_it_ended_is_said_of_each_service_once() {
    let start = failed(
        planned(),
        SwitchHalf::Start,
        Some(&running(&["indexer", "player"])),
    );
    assert_eq!(
        said(&start),
        "The switch had stopped: client, tunnel. Running of what it was to start: indexer. Not \
         started, or not running any more: reader."
    );
    let stop = failed(planned(), SwitchHalf::Stop, Some(&running(&["tunnel"])));
    assert_eq!(
        said(&stop),
        "The switch had stopped: client. Still running: tunnel. Not started, or not running any \
         more: reader, indexer."
    );
    let unread = said(&failed(planned(), SwitchHalf::Start, None));
    assert!(unread.ends_with("The engine does not say what runs of these: reader, indexer."));
    assert_eq!(said(&Switched::default()), "");
}
