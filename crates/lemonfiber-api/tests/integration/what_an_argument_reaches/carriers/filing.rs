//! Where the actions that write a file of the stack's own words carry what they were
//! given: a support bundle and an export of the services' log lines.

use lemonfiber_api::actions::Arguments;
use lemonfiber_core::app::{Command, Exporting, Gathering, Selecting, Surfacing};
use lemonfiber_core::bundle::run::Wanted;
use lemonfiber_core::bundle::Filenames;

use super::super::acting::LOGS;

/// The selection an export the core reads holds, where the command is one.
pub(super) fn selected(command: &Command) -> Option<&Selecting> {
    match command {
        Command::Surface(Surfacing::Export(Exporting::Selected(selecting))) => Some(selecting),
        _ => None,
    }
}

/// Whether the command was told to produce the file rather than describe one.
pub(super) fn carries_write(command: &Command) -> bool {
    matches!(command, Command::Support(Gathering { write: true, .. }))
}

/// Whether the command has the log window it was given in it.
pub(super) fn carries_logs(command: &Command) -> bool {
    matches!(command, Command::Support(Gathering { wanted, .. }) if wanted.lines == LOGS)
}

/// Whether the command was told to leave media filenames as they are.
pub(super) fn carries_filenames(command: &Command) -> bool {
    matches!(
        command,
        Command::Support(Gathering {
            wanted: Wanted {
                filenames: Filenames::Shown,
                ..
            },
            ..
        })
    )
}

/// Whether the command has the settings it was told to show as they are.
pub(super) fn carries_reveal(command: &Command) -> bool {
    matches!(command, Command::Support(Gathering { wanted, .. }) if !wanted.reveal.is_empty())
}

/// Whether the command has the services whose logs it was told to add.
pub(super) fn carries_logs_of(command: &Command) -> bool {
    matches!(command, Command::Support(Gathering { wanted, .. }) if !wanted.logs_of.is_empty())
}

pub(super) fn give_logs_of(given: &mut Arguments) {
    given.logs_of = vec!["jellyfin".to_owned()];
}

pub(super) fn give_write(given: &mut Arguments) {
    given.write = true;
}

pub(super) fn give_logs(given: &mut Arguments) {
    given.logs = Some(LOGS);
}

pub(super) fn give_filenames(given: &mut Arguments) {
    given.filenames = Filenames::Shown;
}

pub(super) fn give_reveal(given: &mut Arguments) {
    given.reveal = vec!["INDEXER_KEY".to_owned()];
}

pub(super) fn give_tail(given: &mut Arguments) {
    given.tail = Some(LOGS);
}

pub(super) fn give_severity(given: &mut Arguments) {
    given.severity = Some("error".to_owned());
}

pub(super) fn give_text(given: &mut Arguments) {
    given.text = Some("disk".to_owned());
}

/// Whether the command has the tail it was given in it.
pub(super) fn carries_tail(command: &Command) -> bool {
    selected(command).is_some_and(|selecting| selecting.tail == LOGS)
}

/// Whether the command has the severity it was given in it.
pub(super) fn carries_severity(command: &Command) -> bool {
    selected(command).is_some_and(|selecting| selecting.least.is_some())
}

/// Whether the command has the text it was given in it.
pub(super) fn carries_text(command: &Command) -> bool {
    selected(command).is_some_and(|selecting| selecting.text.is_some())
}
