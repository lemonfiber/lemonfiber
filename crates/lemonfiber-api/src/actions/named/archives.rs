//! What puts a backup back, and what takes everything lemonfiber keeps away.

use lemonfiber_core::app::restore::{Consent, Kept};
use lemonfiber_core::app::{Command, Restoring};

use super::filled;

/// The removal of everything lemonfiber keeps, `unseen` being the listing it is agreed to though
/// Docker says nothing.
pub(super) fn forgetting(confirm: bool, unseen: Option<String>) -> Command {
    Command::Forget {
        confirm,
        unseen: filled(unseen),
    }
}

/// Restoring one archive, named the way the server can name one, under the consent
/// this run was given.
pub(super) fn restoring(
    name: String,
    repoint: bool,
    consent: Consent,
    without_backup: Option<String>,
) -> Command {
    Command::Restore(Restoring {
        archive: Kept::Named(name),
        repoint,
        consent,
        without_backup: filled(without_backup),
    })
}
