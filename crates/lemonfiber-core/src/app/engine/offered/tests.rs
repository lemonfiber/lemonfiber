use super::{answered, restarting};
use crate::error::codes::life::RESTART_MOVED;
use crate::model::LifecycleReport;
use crate::stack::closure::Plan;
use crate::stack::compose::Action;

/// `services` as the ones an action is over.
fn over(services: &[&str]) -> Vec<String> {
    services
        .iter()
        .map(|service| (*service).to_owned())
        .collect()
}

/// A report of a restart, as a rehearsal would read it.
fn report() -> LifecycleReport {
    LifecycleReport {
        action: "restart".to_owned(),
        plan: Plan {
            forms: vec!["media".to_owned()],
            profiles: std::collections::BTreeSet::new(),
            services: Vec::new(),
            dropped: Vec::new(),
            filtered: Vec::new(),
            footprint: crate::stack::closure::Footprint::default(),
            running: crate::stack::closure::Running::Unasked,
            vanished: Vec::new(),
            installing: Vec::new(),
            restarts: Vec::new(),
            offer: None,
        },
        command: Vec::new(),
        rehearsed: true,
        status: None,
        compose_said: None,
        down: Vec::new(),
        services: Vec::new(),
        condition: None,
        stack_edits: Vec::new(),
        port_conflicts: Vec::new(),
        forwarding: None,
        secured: None,
        watched: None,
        switched: None,
        held: None,
        offer: None,
        unvetted: None,
        moves: Vec::new(),
        installing: Vec::new(),
        restarts: Vec::new(),
        swept: Vec::new(),
        networks_created: Vec::new(),
        networks_recreated: Vec::new(),
        created_again: Vec::new(),
        carried_over: crate::model::CarriedOver::default(),
        passing: None,
        unwatched: None,
        left_over: Vec::new(),
        still_going: Vec::new(),
        fencing: None,
        unfenced: Vec::new(),
        narrowed: None,
        outside_fence: Vec::new(),
        unegressed: Vec::new(),
        waiting: Vec::new(),
        rendering: None,
        unrendered: Vec::new(),
        guards: Vec::new(),
        unsettled: Vec::new(),
        forwarded: None,
        first: crate::model::FirstStart::default(),
    }
}

#[test]
fn a_restart_answers_the_offer_its_services_name() {
    let services = over(&["sonarr", "radarr"]);
    let mut rehearsed = report();
    let restart = Action::Restart(Vec::new());
    assert!(answered(&restart, (&mut rehearsed, &services), None).is_ok());
    let offer = rehearsed.offer.clone();
    assert_eq!(offer.as_deref(), Some(restarting(&services).as_str()));

    let mut again = report();
    assert!(answered(&restart, (&mut again, &services), offer.as_deref()).is_ok());
}

#[test]
fn a_restart_answering_an_offer_for_other_services_is_refused() {
    let offer = restarting(&over(&["sonarr"]));
    let services = over(&["sonarr", "radarr"]);
    let mut now = report();
    let refused = answered(
        &Action::Restart(Vec::new()),
        (&mut now, &services),
        Some(&offer),
    )
    .err();
    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(RESTART_MOVED)
    );
    assert!(refused.is_some_and(|problem| problem.meaning.contains("sonarr, radarr")));
    assert_eq!(now.offer, None, "nothing is offered by a refusal");
}

#[test]
fn only_a_restart_answers_an_offer() {
    let services = over(&["sonarr"]);
    let mut started = report();
    assert!(answered(&Action::Up, (&mut started, &services), Some("anything")).is_ok());
    assert_eq!(started.offer, None);
}
