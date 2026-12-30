//! What a restore is asked with: the archive, and the re-point agreed to with it.

use super::super::acting::{Arguments, Command, ARCHIVE};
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

pub(super) fn give_archive(given: &mut Arguments) {
    given.archive = Some(ARCHIVE.to_owned());
}

pub(super) fn give_repoint(given: &mut Arguments) {
    given.repoint = true;
}
