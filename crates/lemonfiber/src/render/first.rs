//! What first starting a service the stack held back, or one owed a proof, came to:
//! each claim, each part stopped again unclaimed, and each owed proof.

use lemonfiber_core::model::{FirstStart, Unclaimed, Unstopped};
use lemonfiber_core::plugin::Proving;
use lemonfiber_core::seed::Wiring;

use super::Lines;

/// Everything `first` says, where a start first started anything.
pub(super) fn first(first: &FirstStart) -> Lines {
    let mut lines = claims(&first.claimed);
    lines.extend(unclaimed(&first.unclaimed, &first.unstopped));
    let unproved: Vec<Unstopped> = first
        .unstopped
        .iter()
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

/// Each claim a first start asked, or would ask, as a seed says it.
pub(super) fn claims(claimed: &[Wiring]) -> Lines {
    let mut lines = Lines::default();
    if claimed.is_empty() {
        return lines;
    }
    lines.spaced("Claimed as it first started:");
    for wiring in claimed {
        lines.extend(super::seed::connection(wiring));
    }
    lines
}

/// Each part a first start could not claim, stopped again with what started with it but
/// where `unstopped` names it still running.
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
            "was stopped again with each service started with it"
        };
        let unstoppable = left.map_or_else(String::new, |left| {
            format!(" It could not be stopped again: {}.", left.because)
        });
        lines.spaced(format!(
            "{} {what}, since nothing claimed it{through}: {}.{unstoppable} The next start of a \
             form holding it claims it again.",
            one.service, one.why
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
