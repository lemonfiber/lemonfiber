use super::{lifecycle, show};
use crate::render::fixtures::*;
use lemonfiber_core::docker::{Service, State};
use lemonfiber_core::model::LifecycleReport;

#[test]
fn a_service_that_waits_says_what_it_waits_for() {
    let waiting = Service {
        depends_on: vec!["gluetun".to_owned()],
        ..service("client", State::AwaitingGuard, None)
    };
    let text = show(&[waiting]).text();
    assert!(text.contains("waits for gluetun"), "{text}");
    assert!(!text.contains("crash-looping"));

    let unnamed = service("client", State::AwaitingGuard, None);
    let text = show(&[unnamed]).text();
    assert!(text.contains("waits for its guard"), "{text}");
}

#[test]
fn a_guard_held_by_the_waiting_program_alone_is_said_after_a_start() {
    let said = "gluetun does not say where it reads its last rules";
    let report = LifecycleReport {
        guarded_alone: vec![said.to_owned()],
        ..a_lifecycle("up", a_plan("dl", Vec::new()))
    };
    assert!(lifecycle(&report).text().contains(said));
}
