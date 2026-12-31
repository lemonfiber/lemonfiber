//! What removing somebody costs, said before it is done.
//!
//! The shape is the cost first and the confirmation last, because the operator reading
//! this is deciding, not being informed. A summary that leads with "removed" and buries
//! what went is one somebody skims past.
//!
//! **Every figure here is knowable without removing anybody**, which is the whole reason
//! the unconfirmed run is worth having: what it says is not an estimate of what would
//! happen, it is the same reading the confirmed run acts on.

use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::{HouseholdRemoval, Revoked};

use super::Lines;

/// Somebody taken out of the household, or chosen for before a restore lets anybody in.
pub(super) fn going(outcome: &Outcome) -> Lines {
    match outcome {
        Outcome::Removal(report) => removal(report),
        Outcome::HouseholdChoice(report) => super::household_restored::chosen(report),
        _ => Lines::default(),
    }
}

/// What an operator is told when removing somebody, or asking what it would cost.
fn removal(report: &HouseholdRemoval) -> Lines {
    let mut lines = Lines::default();
    lines.put(if report.confirmed {
        format!("{} is no longer in this household.", report.name)
    } else {
        format!("Removing {} would take all of this:", report.name)
    });

    lines.spaced(format!("  {}", report.watch_history));

    lines.put(asked_for(report));

    if !report.asks_through_the_request_service {
        // Said rather than left silent: an operator who expected two revocations and
        // saw one has to be told which, and that nothing failed.
        lines.put(
            "  The request service holds no account for them, so there was none there to \
             take."
                .to_owned(),
        );
    }

    // Read off what was revoked rather than off the flag beside it. Saying it twice —
    // once from `confirmed`, once from `revoked` — is two accounts of one fact that can
    // disagree, and it left a sentence for a state that cannot arise: a confirmed run
    // that revoked nothing. Taken from `revoked` alone, every ending is one that happens.
    lines.spaced(match report.revoked {
        Revoked::Everywhere if report.own_account.is_some() => {
            "Nothing here is shared with them any more.".to_owned()
        }
        Revoked::Everywhere => "Both accounts are gone.".to_owned(),
        Revoked::MediaServerOnly if report.own_account.is_some() => {
            "The media server is not shared with them any more. The request service still holds \
             an account for them — see below."
                .to_owned()
        }
        Revoked::MediaServerOnly => {
            "The media server's account is gone. The request service's is not — see below."
                .to_owned()
        }
        Revoked::Nothing => format!(
            "Nothing has been removed. Run `{}` to go ahead.",
            report.going_ahead()
        ),
    });

    for finding in &report.findings {
        lines.put(format!("  ! {finding}"));
    }
    lines
}

/// The line about what they asked for, in the number the operator is deciding about.
///
/// **Destroyed, not transferred.** The request service removes them by hand so a title
/// still waiting goes back to being unrequested; saying "removed" alone would let
/// somebody read it as the requests surviving under another name.
fn asked_for(report: &HouseholdRemoval) -> String {
    match (report.requests, report.confirmed) {
        (0, _) => "  Nothing they asked for — they had no requests outstanding.".to_owned(),
        (1, true) => "  The one thing they asked for, which no longer exists.".to_owned(),
        (1, false) => "  The one thing they asked for, which stops existing.".to_owned(),
        (many, true) => format!("  The {many} things they asked for, which no longer exist."),
        (many, false) => format!("  The {many} things they asked for, which stop existing."),
    }
}

#[cfg(test)]
mod tests;
