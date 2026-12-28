//! The offer an update answers, and what changed since one that no longer stands was read.
//!
//! The steps are named as one, and each service the update stops on its own, so that a refusal
//! says which of them was started or stopped in between.

use std::collections::BTreeSet;

use lemonfiber_manifest::Manifest;

use crate::agreement::{joined, over};
use crate::app::Ctx;
use crate::error::codes::update::UPDATE_MOVED;
use crate::error::{Problem, Remedy, State};
use crate::update::Change;

/// What joins the parts [`offered`] names.
const BETWEEN: char = '-';

/// The offer an update answers: each step, by the service it moves and the releases it moves
/// between, with each move in place, by its plugin and its install's offer; and each service of
/// `interrupts`, which it stops.
pub(super) fn offered(changes: &[Change], moves: &[String], interrupts: &[String]) -> String {
    let steps: Vec<&str> = changes
        .iter()
        .flat_map(|change| {
            [
                change.service.as_str(),
                change.current.as_str(),
                change.target.as_str(),
            ]
        })
        .chain(moves.iter().map(String::as_str))
        .collect();
    let stopped = interrupts.iter().map(|service| over(&[service]));
    joined(
        &std::iter::once(over(&steps))
            .chain(stopped)
            .collect::<Vec<String>>(),
    )
}

/// What changed between the update `answered` was read of and the one `standing` names, which
/// stops `interrupts`: its steps, or where those are the same each service started since and
/// each of `known` that stopped.
pub(super) fn since(
    answered: &str,
    standing: &str,
    interrupts: &[String],
    known: &BTreeSet<String>,
) -> Vec<String> {
    let steps = |offer: &str| offer.split(BETWEEN).next().map(str::to_owned);
    if steps(answered) != steps(standing) {
        return vec!["the steps it would take changed".to_owned()];
    }
    let held = |offer: &str, service: &String| {
        let named = over(&[service]);
        offer.split(BETWEEN).skip(1).any(|part| part == named)
    };
    let started = interrupts
        .iter()
        .filter(|service| !held(answered, service))
        .map(|service| format!("{service} was started"));
    let stopped = known
        .iter()
        .filter(|service| held(answered, service) && !held(standing, service))
        .map(|service| format!("{service} stopped"));
    started.chain(stopped).collect()
}

/// Every service the stack and each installed plugin declares.
pub(super) fn known(ctx: &Ctx, manifest: &Manifest) -> BTreeSet<String> {
    let register = crate::app::plugins::read_or_empty(ctx);
    let placed = register
        .installed()
        .iter()
        .flat_map(|one| &one.services)
        .map(|placed| placed.service.clone());
    manifest
        .services
        .iter()
        .map(|service| service.id.clone())
        .chain(placed)
        .collect()
}

/// An update answering an offer that is not the one standing now, for what changed `since`.
pub(super) fn moved(answered: &str, standing: &str, since: &[String]) -> Problem {
    let changed = if since.is_empty() {
        "what it stops is not what it said it would".to_owned()
    } else {
        since.join(", ")
    };
    Problem::new(
        UPDATE_MOVED,
        "That agreement was given for a different update",
        format!(
            "Since it was read, {changed}. It answered {answered}, and the update now names \
             {standing}. Nothing was updated."
        ),
        Remedy::new("Look at the update again, and agree to what it says now")
            .with_detail("lemonfiber update stack"),
    )
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
