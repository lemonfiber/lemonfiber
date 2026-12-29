//! What first starting a service the stack held back, or one owed a proof, came to:
//! each claim, each part stopped again unclaimed, each part whose holder could not be
//! checked, and each owed proof.

use lemonfiber_core::model::{FirstStart, Unchecked, Unclaimed, Unstopped};
use lemonfiber_core::plugin::Proving;
use lemonfiber_core::seed::{State, Wiring};

use super::Lines;

/// Everything `first` says, where a start first started anything.
pub(super) fn first(first: &FirstStart) -> Lines {
    let mut lines = claims(&first.claimed);
    lines.extend(opened(&first.opened));
    lines.extend(super::unowned::unowned(&first.unowned));
    lines.extend(unclaimed(&first.unclaimed, &first.unstopped));
    lines.extend(unchecked(&first.unchecked));
    let unproved: Vec<Unstopped> = first
        .unstopped
        .iter()
        .filter(|one| beside(&first.unclaimed, &first.unstopped, one).is_none())
        .filter(|one| {
            !first
                .unclaimed
                .iter()
                .any(|part| part.service == one.service)
        })
        .cloned()
        .collect();
    lines.extend(owed(
        &first.proved,
        (&first.stopped, &unproved),
        first.unasked.as_deref(),
    ));
    lines
}

/// Each claim a first start made, or would make, as a seed says it, and each part it found
/// somebody else holds; a claim that did not hold is said where its part is.
pub(super) fn claims(claimed: &[Wiring]) -> Lines {
    let mut lines = Lines::default();
    let held = |wiring: &&Wiring| matches!(wiring.state, State::Wired | State::WouldWire { .. });
    let theirs = |wiring: &&Wiring| matches!(wiring.state, State::Refused { .. });
    for (heading, said) in [
        (
            "Claimed as it first started:",
            claimed.iter().filter(held).collect::<Vec<_>>(),
        ),
        (
            "Held by somebody else, so left running as it is:",
            claimed.iter().filter(theirs).collect(),
        ),
    ] {
        if said.is_empty() {
            continue;
        }
        lines.spaced(heading);
        for wiring in said {
            lines.extend(super::seed::connection(wiring));
        }
    }
    lines
}

/// Each part it opened or closed to the household, and each it could not.
pub(super) fn opened(opened: &[Wiring]) -> Lines {
    let mut lines = Lines::default();
    if opened.is_empty() {
        return lines;
    }
    lines.spaced("What the household reaches now:");
    for wiring in opened {
        lines.extend(super::seed::connection(wiring));
    }
    lines
}

/// Each part a first start could not claim, stopped again but where `unstopped` names it
/// still running.
fn unclaimed(unclaimed: &[Unclaimed], unstopped: &[Unstopped]) -> Lines {
    let mut lines = Lines::default();
    for one in unclaimed {
        let through = one
            .adapter
            .as_ref()
            .map_or_else(String::new, |adapter| format!(" through {adapter}"));
        let left = unstopped.iter().find(|left| left.service == one.service);
        let what = if left.is_some() {
            "could not be claimed and is still running"
        } else {
            "was stopped again"
        };
        let with: Vec<&str> = unstopped
            .iter()
            .filter(|other| beside(unclaimed, unstopped, other) == Some(one.service.as_str()))
            .map(|other| other.service.as_str())
            .collect();
        let unstoppable = left.map_or_else(String::new, |left| {
            let also = if with.is_empty() {
                String::new()
            } else {
                format!(
                    " {} started with it, and is still running too.",
                    with.join(", ")
                )
            };
            format!(" It could not be stopped again: {}.{also}", left.because)
        });
        lines.spaced(format!(
            "{} {what}, since nothing claimed it{through}: {}.{unstoppable} The next start of a \
             form holding it claims it again.",
            one.service, one.why
        ));
    }
    lines
}

/// Each service a stop of a part lemonfiber could not claim left running, said under
/// the refusal it raises.
pub(super) fn left_running(unstopped: &[Unstopped]) -> Lines {
    let mut lines = Lines::default();
    for one in unstopped {
        lines.spaced(format!(
            "{}: {} could not be claimed and is still running, since stopping it again \
             failed: {}",
            lemonfiber_error::codes::life::UNCLAIMED_RUNNING,
            one.service,
            one.because
        ));
    }
    lines
}

/// The part `one`, still running, was started with, where it is no part `unclaimed` names
/// and the stop that failed for such a part, as `unstopped` says, failed for it too.
fn beside<'u>(
    unclaimed: &'u [Unclaimed],
    unstopped: &[Unstopped],
    one: &Unstopped,
) -> Option<&'u str> {
    if unclaimed.iter().any(|part| part.service == one.service) {
        return None;
    }
    unclaimed
        .iter()
        .find(|part| {
            unstopped
                .iter()
                .any(|left| left.service == part.service && left.because == one.because)
        })
        .map(|part| part.service.as_str())
}

/// Each part lemonfiber's record says it holds whose holder a start could not check, left
/// running.
pub(super) fn unchecked(unchecked: &[Unchecked]) -> Lines {
    let mut lines = Lines::default();
    for one in unchecked {
        lines.spaced(format!(
            "Warning: who holds {} could not be checked through {}, so it was left running, \
             as lemonfiber's record says it holds it: {}. Run lemonfiber doctor once it \
             answers.",
            one.service, one.adapter, one.why
        ));
    }
    lines
}

/// What asking the proofs owed each service an act started came to: each proof, each
/// service stopped again because one did not hold, each that could not be, with why, and
/// why none could be asked where they could not.
pub(super) fn owed(
    proved: &[Proving],
    (stopped, unstopped): (&[String], &[Unstopped]),
    unasked: Option<&str>,
) -> Lines {
    let mut lines = Lines::default();
    if let Some(why) = unasked {
        lines.spaced(format!(
            "What the proofs owed what it started came to is not settled: {why}"
        ));
    }
    for one in proved {
        lines.put(format!(
            "  proved       {} — {}",
            one.proof,
            one.came_to
                .as_ref()
                .map_or_else(|| "not asked".to_owned(), super::plugin::machine::came_to)
        ));
    }
    if !stopped.is_empty() {
        lines.spaced(format!(
            "Stopped again, because a proof owed did not hold, its proofs still owed: {}",
            stopped.join(", ")
        ));
    }
    for one in unstopped {
        lines.spaced(format!(
            "{} is still running: a proof owed it did not hold, and it could not be stopped \
             again: {}",
            one.service, one.because
        ));
    }
    lines
}

#[cfg(test)]
mod tests;
