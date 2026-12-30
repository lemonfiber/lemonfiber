//! What a removal is asked with: which it is, and the listing it is agreed to by.

use super::super::acting::{Arguments, Command, OFFER, REMOVAL};
use lemonfiber_core::uninstall::Tier;

pub(super) fn give_tier(given: &mut Arguments) {
    given.tier = Some(REMOVAL.to_owned());
}

/// Whether the command has the removal it was told to read in it.
pub(super) fn carries_tier(command: &Command) -> bool {
    matches!(command, Command::Uninstall(asked) if asked.tier == Tier::Services)
}

pub(super) fn give_without_backup(given: &mut Arguments) {
    given.without_backup = Some(OFFER.to_owned());
}

/// Whether the command has the removal or the restore that is agreed to without a backup in it.
pub(super) fn carries_without_backup(command: &Command) -> bool {
    let given = match command {
        Command::Uninstall(asked) => &asked.without_backup,
        Command::Restore(asked) => &asked.without_backup,
        _ => return false,
    };
    given.as_deref() == Some(OFFER)
}

pub(super) fn give_unseen(given: &mut Arguments) {
    given.unseen = Some(OFFER.to_owned());
}

/// Whether the command has the listing in it that is agreed to while nothing says what runs.
pub(super) fn carries_unseen(command: &Command) -> bool {
    matches!(command, Command::Forget { unseen, .. } if unseen.as_deref() == Some(OFFER))
}
