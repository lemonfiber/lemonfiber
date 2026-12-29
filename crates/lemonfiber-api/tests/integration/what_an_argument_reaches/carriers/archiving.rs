//! What a restore is asked with: the archive, and what is agreed to of it.

use super::super::acting::{Arguments, Command, ARCHIVE, OFFER};
use lemonfiber_core::app::restore::Kept;
use lemonfiber_core::app::Restoring;

/// Whether the command has the archive it was named in it, as a name rather than a
/// path — which is the whole of what a browser may ask to be read.
pub(super) fn carries_archive(command: &Command) -> bool {
    matches!(command, Command::Restore(Restoring { archive: Kept::Named(name), .. }) if name == ARCHIVE)
}

/// Whether the command has the accepted re-point in it.
pub(super) fn carries_repoint(command: &Command) -> bool {
    matches!(command, Command::Restore(Restoring { repoint: true, .. }))
}

/// Whether the command has the restore that is agreed to without a backup in it.
pub(super) fn carries_without_backup(command: &Command) -> bool {
    matches!(command, Command::Restore(asked) if asked.without_backup.as_deref() == Some(OFFER))
}

pub(super) fn give_archive(given: &mut Arguments) {
    given.archive = Some(ARCHIVE.to_owned());
}

pub(super) fn give_repoint(given: &mut Arguments) {
    given.repoint = true;
}

pub(super) fn give_without_backup(given: &mut Arguments) {
    given.without_backup = Some(OFFER.to_owned());
}
