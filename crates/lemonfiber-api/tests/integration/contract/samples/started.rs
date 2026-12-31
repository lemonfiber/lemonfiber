//! A start, as an answer names it.

use lemonfiber_core::model::LifecycleReport;

use super::built::plan;

/// A start that met a port somebody else holds and left a run going.
pub(super) fn a_start() -> LifecycleReport {
    LifecycleReport {
        action: "up".to_owned(),
        plan: plan(),
        command: vec!["docker".to_owned()],
        rehearsed: false,
        status: Some(0),
        compose_said: None,
        down: Vec::new(),
        services: Vec::new(),
        condition: Some(lemonfiber_core::docker::Condition::Active),
        stack_edits: Vec::new(),
        port_conflicts: vec![lemonfiber_core::model::ConflictReport {
            port: 8989,
            wanted_by: "sonarr".to_owned(),
            held_by: "somebody-elses/sonarr".to_owned(),
        }],
        forwarding: None,
        secured: None,
        watched: None,
        since_restore: None,
        after_restore: None,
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
        passing: None,
        unwatched: None,
        left_over: Vec::new(),
        still_going: vec![a_run_going()],
        fencing: None,
        unfenced: Vec::new(),
        narrowed: None,
        outside_fence: Vec::new(),
        unegressed: Vec::new(),
        waiting: Vec::new(),
        rendering: None,
        unrendered: Vec::new(),
        guards: Vec::new(),
        unsettled: what_did_not_follow(),
        forwarded: None,
        first: lemonfiber_core::model::FirstStart::default(),
    }
}

/// A step after an act that did not come through, with the command that tries it again.
pub(super) fn what_did_not_follow() -> Vec<lemonfiber_core::model::Unsettled> {
    vec![lemonfiber_core::model::Unsettled {
        step: "The proxy's routes".to_owned(),
        why: "caddy is not answering".into(),
        remedy: lemonfiber_error::Remedy::new("Try it again once it answers")
            .with_detail("lemonfiber seed"),
    }]
}

/// A run of a scheduled service that goes on after a stop.
pub(super) fn a_run_going() -> lemonfiber_core::model::StillGoing {
    lemonfiber_core::model::StillGoing {
        service: "configarr".to_owned(),
        stop: "docker stop 1a2b3c4d5e6f".to_owned(),
    }
}

/// Containers a removal could not see.
pub(super) fn an_unseen() -> lemonfiber_core::uninstall::Unseen {
    lemonfiber_core::uninstall::Unseen {
        said: "Docker does not answer".to_owned(),
        clean_up: "docker rm -f a-container".to_owned(),
        in_place: vec!["/home/op/.local/share/lemonfiber/stack/config/sonarr".to_owned()],
    }
}
