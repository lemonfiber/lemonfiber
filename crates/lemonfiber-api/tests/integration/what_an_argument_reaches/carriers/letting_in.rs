//! Where each argument an invitation or a reset takes is carried in the command it reaches.

use super::{AGE, LIBRARY, UNRATED};
use lemonfiber_api::actions::Arguments;
use lemonfiber_core::app::{Command, Inviting, Reissuing};
use lemonfiber_core::ports::service::Unrated;

/// Whether the command has the libraries it was told they may open in it.
pub(super) fn carries_libraries(command: &Command) -> bool {
    matches!(command, Command::Invite(Inviting { allowance, .. })
        if allowance.libraries.iter().any(|named| named == LIBRARY))
}

pub(super) fn give_libraries(given: &mut Arguments) {
    given.libraries = vec![LIBRARY.to_owned()];
}

/// Whether the command has the age limit it was given in it, as the age it was given
/// as — the media server keeps an age, so there is nothing here to translate.
pub(super) fn carries_age_limit(command: &Command) -> bool {
    matches!(command, Command::Invite(Inviting { allowance, .. }) if allowance.age_limit == Some(AGE))
}

pub(super) fn give_age_limit(given: &mut Arguments) {
    given.age_limit = Some(AGE);
}

/// Whether the command has the choice about unrated content it was given in it.
///
/// The word given is the one a restriction does *not* default to, so a command that
/// dropped it and fell to the default cannot pass for one that carried it.
pub(super) fn carries_unrated(command: &Command) -> bool {
    matches!(command, Command::Invite(Inviting { allowance, .. })
        if allowance.unrated == Some(Unrated::LetThrough))
}

pub(super) fn give_unrated(given: &mut Arguments) {
    given.unrated = Some(UNRATED.to_owned());
}

/// Whether the command gives a one-time code beside the link.
pub(super) fn carries_with_code(command: &Command) -> bool {
    matches!(
        command,
        Command::Invite(Inviting {
            with_code: true,
            ..
        }) | Command::Reissue(Reissuing {
            with_code: true,
            ..
        })
    )
}

pub(super) fn give_with_code(given: &mut Arguments) {
    given.with_code = true.into();
}

/// Whether the command says that a device is lost.
pub(super) fn carries_lost(command: &Command) -> bool {
    matches!(command, Command::Reissue(Reissuing { lost: true, .. }))
}

pub(super) fn give_lost(given: &mut Arguments) {
    given.lost = true.into();
}
