//! A start, as an answer names it.

use lemonfiber_core::model::LifecycleReport;

use super::built::{a_run_going, plan, what_did_not_follow};

/// A start that met a port somebody else holds and left a run going.
pub(super) fn a_start() -> LifecycleReport {
    LifecycleReport {
        action: "up".to_owned(),
        plan: plan(),
        command: vec!["docker".to_owned()],
        rehearsed: false,
        status: Some(0),
        compose_said: None,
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
        passing: None,
        unwatched: None,
        left_over: Vec::new(),
        still_going: vec![a_run_going()],
        fencing: None,
        unfenced: Vec::new(),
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
