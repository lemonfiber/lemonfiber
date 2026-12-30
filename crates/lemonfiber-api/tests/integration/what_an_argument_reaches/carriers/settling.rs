//! Where each argument a change to a key, a setting or a secret takes is carried in the
//! command it reaches.

use super::super::acting::OFFER;
use lemonfiber_api::actions::{Arguments, Handed};
use lemonfiber_core::app::{Command, Setting, Settling};
use lemonfiber_core::repair::run::Consent;

/// The value given, apart from what an action is handed by default.
const VALUE: &str = "/media";

/// The setting given, apart from what an action is handed by default.
const SETTING: &str = "seerr:log-level";

/// Whether the command has the configuration key it was given in it.
pub(super) fn carries_key(command: &Command) -> bool {
    matches!(command, Command::ConfigSet(Setting { key, .. }) if key == "DATA_ROOT")
}

pub(super) fn give_key(given: &mut Arguments) {
    given.key = Some("DATA_ROOT".to_owned());
}

/// The secret given, apart from what an action is handed by default.
const SECRET: &str = "wireguard:private-key";

/// Whether the command has the value it was given for a key, or for a secret, in it.
pub(super) fn carries_value(command: &Command) -> bool {
    match command {
        Command::ConfigSet(Setting { value, .. }) => value == VALUE,
        Command::Settings(Settling::Secret { value, .. }) => value.as_str() == VALUE,
        _ => false,
    }
}

/// Whether the command has the secret it was given in it.
pub(super) fn carries_secret(command: &Command) -> bool {
    matches!(command, Command::Settings(Settling::Secret { secret, .. }) if secret == SECRET)
}

pub(super) fn give_secret(given: &mut Arguments) {
    given.secret = Some(SECRET.to_owned());
}

pub(super) fn give_value(given: &mut Arguments) {
    given.value = Some(Handed(VALUE.to_owned()));
}

/// Whether the command has each setting it was given in it, with the value it was given.
pub(super) fn carries_values(command: &Command) -> bool {
    matches!(
        command,
        Command::Settings(Settling::Set { values, .. })
            if values.get(SETTING).map(String::as_str) == Some(VALUE)
    )
}

pub(super) fn give_values(given: &mut Arguments) {
    given.values = [(SETTING.to_owned(), VALUE.to_owned())].into();
}

/// Whether the command has the settings it was given in it.
pub(super) fn carries_settings(command: &Command) -> bool {
    matches!(
        command,
        Command::Settings(Settling::Clear { settings, .. }) if settings == &[SETTING]
    )
}

pub(super) fn give_settings(given: &mut Arguments) {
    given.settings = vec![SETTING.to_owned()];
}

/// Whether a change to a setting has the offer it answered in it, which is its only yes.
pub(super) fn agreed(settling: &Settling) -> bool {
    match settling {
        Settling::Set { agreement, .. } | Settling::Clear { agreement, .. } => {
            agreement.as_deref() == Some(OFFER)
        }
        Settling::Read | Settling::Secret { .. } => false,
    }
}

/// Whether a repairing run was told yes, in either of the two ways of saying it.
///
/// A repair carries the agreement inside the consent rather than beside it, because
/// what was agreed to and whether anything was are one decision. An offer is the
/// only shape that carries no yes, which is what makes it the offer.
pub(super) fn carries_a_yes(command: &Command) -> bool {
    match command {
        Command::Repair { consent, .. } => !matches!(consent, Consent::Offer),
        _ => false,
    }
}
