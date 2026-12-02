//! Each automation the stack runs, as `lemonfiber automations` says it.

use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::{Automation, AutomationKind, AutomationsReport, ProofState};

use crate::render::news::moment;
use crate::render::Lines;

#[cfg(test)]
mod tests;

/// What watches the stack from outside, or each automation running beside it.
pub(in crate::render) fn beside(outcome: &Outcome) -> Lines {
    match outcome {
        Outcome::Watcher(report) => super::watcher(report),
        Outcome::Automations(report) => automations(report),
        _ => Lines::default(),
    }
}

/// Each automation by what it does and what runs it, whether it is proved, against what,
/// when it was last checked and why it is not working; or that the stack runs none.
pub(super) fn automations(report: &AutomationsReport) -> Lines {
    let mut lines = Lines::default();
    if report.automations.is_empty() {
        lines.put("This stack runs no automation beside its services.");
    }
    for automation in &report.automations {
        automated(&mut lines, automation);
    }
    lines
}

/// One automation's lines.
fn automated(lines: &mut Lines, automation: &Automation) {
    let proof = &automation.proof;
    lines.put(format!(
        "{} {}: {}, against {}",
        doing(automation.kind),
        automation.name,
        proved(proof.state),
        proof.against
    ));
    match proof.checked {
        Some(at) => lines.put(format!("  last checked {}", moment(at))),
        None => lines.put("  never checked yet"),
    }
    if let Some(why) = &proof.why {
        lines.put(format!("  {why}"));
    }
}

/// What an automation of `kind` does, in words.
const fn doing(kind: AutomationKind) -> &'static str {
    match kind {
        AutomationKind::CrossSeed => "Cross-seeding by",
        AutomationKind::Announce => "Announce grabbing by",
        AutomationKind::QualitySync => "Quality-profile sync by",
        AutomationKind::Cleanup => "Library cleanup by",
        AutomationKind::PlaybackStats => "Playback statistics by",
        AutomationKind::Metrics => "Metrics by",
    }
}

/// What a proof came to, in words.
const fn proved(state: ProofState) -> &'static str {
    match state {
        ProofState::Working => "working",
        ProofState::Unproven => "not proved yet",
        ProofState::Unknown => "cannot be told",
    }
}
