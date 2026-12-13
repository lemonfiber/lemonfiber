//! The acts on the automations a stack runs beside its services: a cross-seed pass and its
//! proof, and an announce watcher's filters read again, a line replayed and its proof.

use lemonfiber_core::app::{AnnounceAction, Automating, Command, CrossSeedAction};

use super::{Arguments, Refused};

/// Every act on an automation.
const ABOUT: [&str; 5] = [
    "cross-seed-search",
    "cross-seed-prove",
    "announce-reload",
    "announce-replay",
    "announce-prove",
];

/// Whether this action acts on an automation.
pub(super) fn about_automations(action: &str) -> bool {
    ABOUT.contains(&action)
}

/// What the action asks the core for.
///
/// # Errors
///
/// Where a replay names no tracker.
pub(super) fn asked_for(action: &str, given: Arguments) -> Result<Command, Refused> {
    Ok(Command::Automations(match action {
        "cross-seed-search" => Automating::CrossSeed(CrossSeedAction::Search),
        "cross-seed-prove" => Automating::CrossSeed(CrossSeedAction::Prove),
        "announce-reload" => Automating::Announce(AnnounceAction::Reload),
        "announce-replay" => Automating::Announce(AnnounceAction::Replay {
            line: given.line.unwrap_or_default(),
            tracker: given.tracker.ok_or_else(|| Refused::Missing {
                action: action.to_owned(),
                argument: "tracker".to_owned(),
            })?,
            filter: given.filter,
        }),
        _ => Automating::Announce(AnnounceAction::Prove),
    }))
}
