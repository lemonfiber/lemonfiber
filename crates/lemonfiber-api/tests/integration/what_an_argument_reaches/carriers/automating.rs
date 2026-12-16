//! Where each argument replaying an announce line, or hiding a viewing history, takes is
//! carried in the command it reaches.

use super::super::acting::{CARRIES, FILTER, TRACKER};
use lemonfiber_api::actions::Arguments;
use lemonfiber_core::app::{AnnounceAction, Automating, Command, WatchedAction};

fn replayed(command: &Command) -> Option<(&str, &str, Option<&str>)> {
    match command {
        Command::Automations(Automating::Announce(AnnounceAction::Replay {
            line,
            tracker,
            filter,
        })) => Some((line, tracker, filter.as_deref())),
        _ => None,
    }
}

/// Whether the command has the announce line it was given in it.
pub(super) fn replays_line(command: &Command) -> bool {
    replayed(command).is_some_and(|(line, _, _)| line == CARRIES)
}

/// Whether the command has the tracker it was given in it.
pub(super) fn carries_tracker(command: &Command) -> bool {
    replayed(command).is_some_and(|(_, tracker, _)| tracker == TRACKER)
}

pub(super) fn give_tracker(given: &mut Arguments) {
    given.tracker = Some(TRACKER.to_owned());
}

/// Whether the command has the filter it was given in it.
pub(super) fn carries_filter(command: &Command) -> bool {
    replayed(command).is_some_and(|(_, _, filter)| filter == Some(FILTER))
}

pub(super) fn give_filter(given: &mut Arguments) {
    given.filter = Some(FILTER.to_owned());
}

/// Whether the command hides a viewing history as it was told, the other way from what
/// the action is handed without it.
pub(super) fn carries_hidden(command: &Command) -> bool {
    matches!(
        command,
        Command::Automations(Automating::Watched(WatchedAction::Hide {
            hidden: false,
            ..
        }))
    )
}

pub(super) fn give_hidden(given: &mut Arguments) {
    given.hidden = Some(false);
}
