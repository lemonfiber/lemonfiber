use lemonfiber_core::model::{Automation, AutomationKind, AutomationsReport, Proof, ProofState};

use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::StuckReport;

use super::{automations, beside};
use crate::render::news::moment;

/// An automation of `kind` run by `name`, its proof `state`, checked at `checked`.
fn one(kind: AutomationKind, name: &str, state: ProofState, checked: Option<u64>) -> Automation {
    Automation {
        kind,
        name: name.to_owned(),
        proof: Proof {
            state,
            checked,
            against: "sonarr's custom formats and scores".to_owned(),
            why: (state != ProofState::Working).then(|| "nothing read the scores back".to_owned()),
        },
    }
}

#[test]
fn a_stack_running_no_automation_says_so() {
    assert_eq!(
        automations(&AutomationsReport::default()).text(),
        "This stack runs no automation beside its services."
    );
}

#[test]
fn each_automation_is_said_with_its_proof_when_it_was_checked_and_why() {
    let said = automations(&AutomationsReport {
        automations: vec![
            one(
                AutomationKind::QualitySync,
                "recyclarr",
                ProofState::Working,
                Some(1_795_563_600),
            ),
            one(
                AutomationKind::CrossSeed,
                "cross-seed",
                ProofState::Unproven,
                None,
            ),
            one(
                AutomationKind::Announce,
                "autobrr",
                ProofState::Unknown,
                None,
            ),
            one(
                AutomationKind::Cleanup,
                "maintainerr",
                ProofState::Unproven,
                None,
            ),
            one(
                AutomationKind::PlaybackStats,
                "tautulli",
                ProofState::Unproven,
                None,
            ),
            one(
                AutomationKind::Metrics,
                "prometheus",
                ProofState::Unproven,
                None,
            ),
        ],
    })
    .text();
    for expected in [
        "Quality-profile sync by recyclarr: working, against sonarr's custom formats and scores"
            .to_owned(),
        format!("  last checked {}", moment(1_795_563_600)),
        "Cross-seeding by cross-seed: not proved yet".to_owned(),
        "  never checked yet".to_owned(),
        "  nothing read the scores back".to_owned(),
        "Announce grabbing by autobrr: cannot be told".to_owned(),
        "Library cleanup by maintainerr".to_owned(),
        "Playback statistics by tautulli".to_owned(),
        "Metrics by prometheus".to_owned(),
    ] {
        assert!(said.contains(&expected), "{expected} in {said}");
    }
}

#[test]
fn what_runs_beside_the_stack_is_said_and_nothing_else_is() {
    assert_eq!(
        beside(&Outcome::Automations(AutomationsReport::default())).text(),
        automations(&AutomationsReport::default()).text()
    );
    assert!(beside(&Outcome::Stuck(StuckReport::default()))
        .text()
        .is_empty());
}
