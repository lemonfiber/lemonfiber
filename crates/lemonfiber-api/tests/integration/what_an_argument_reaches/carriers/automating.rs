//! Where each argument replaying an announce line, changing a filter, or hiding a viewing
//! history takes is carried in the command it reaches.

use super::super::acting::{filtered, CARRIES, FILTER, TRACKER};
use lemonfiber_api::actions::Arguments;
use lemonfiber_core::app::{
    AnnounceAction, Automating, Command, FilterAction, WatchedAction, Which,
};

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

/// The revision the sweep gives, another than what the action is handed without it.
const READ_AT: &str = "8";

fn filtering(command: &Command) -> Option<&FilterAction> {
    match command {
        Command::Automations(Automating::Announce(AnnounceAction::Filter(asked))) => Some(asked),
        _ => None,
    }
}

/// The filter a command names by its id.
pub(super) fn filter_named(command: &Command) -> Option<&str> {
    match filtering(command)? {
        FilterAction::Save {
            replaces: Some((id, _)),
            ..
        }
        | FilterAction::Switch {
            which: Which::Id(id),
            ..
        }
        | FilterAction::Remove {
            which: Which::Id(id),
            ..
        } => Some(id),
        _ => None,
    }
}

/// Whether the command has the yes to removing a filter, or to taking one over.
pub(super) fn agrees_to_filter(command: &Command) -> bool {
    matches!(
        filtering(command),
        Some(FilterAction::Remove { confirm: true, .. } | FilterAction::Save { confirm: true, .. })
    )
}

/// Whether the command has the filter it was given, whole, in it.
pub(super) fn carries_announce_filter(command: &Command) -> bool {
    matches!(
        filtering(command),
        Some(FilterAction::Save { drafted, .. }) if drafted.priority == 1
    )
}

pub(super) fn give_announce_filter(given: &mut Arguments) {
    given.announce_filter = Some(lemonfiber_core::app::DraftedFilter {
        priority: 1,
        ..filtered()
    });
}

/// Whether the command has the revision it was given in it.
pub(super) fn carries_revision(command: &Command) -> bool {
    let read_at = match filtering(command) {
        Some(FilterAction::Save { replaces, .. }) => {
            replaces.as_ref().map(|(_, revision)| revision.as_str())
        }
        Some(FilterAction::Switch { revision, .. } | FilterAction::Remove { revision, .. }) => {
            revision.as_deref()
        }
        _ => None,
    };
    read_at == Some(READ_AT)
}

pub(super) fn give_revision(given: &mut Arguments) {
    given.revision = Some(READ_AT.to_owned());
}

/// Whether the command switches a filter as it was told, the other way from what the action
/// is handed without it.
pub(super) fn carries_enabled(command: &Command) -> bool {
    matches!(
        filtering(command),
        Some(FilterAction::Switch { enabled: false, .. })
    )
}

pub(super) fn give_enabled(given: &mut Arguments) {
    given.enabled = Some(false);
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
