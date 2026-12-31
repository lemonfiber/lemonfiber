//! The acts that change what the stack is set to: a configuration key, a setting a
//! service's environment reads, and a secret a service waits for.
//!
//! Apart from the table that names them for the reason the quality choice is: four
//! rows reading fields no other row reads, where a missing subject is the only thing any
//! of them can refuse. Whether a name is a setting, a secret or a configuration key is
//! the core's answer.

use lemonfiber_core::app::{Command, Entered, Setting, Settling};

use super::{filled, Arguments, Handed, Refused};

/// Every act on what the stack is set to.
const ABOUT: [&str; 4] = [
    "config-set",
    "settings-set",
    "settings-clear",
    "settings-secret",
];

/// Whether this action changes what the stack is set to.
pub(super) fn about_settings(action: &str) -> bool {
    ABOUT.contains(&action)
}

/// What the action asks the core for, or why it asks nothing.
///
/// A value is carried as exactly what was written, an empty one included, because a
/// setting may be set to nothing.
///
/// # Errors
///
/// Where the key, the value, or the settings the action needs were not given.
pub(super) fn asked_for(action: &str, given: Arguments) -> Result<Command, Refused> {
    let Arguments {
        key,
        secret,
        value,
        values,
        secrets,
        settings,
        offer,
        confirm,
        wait,
        ..
    } = given;
    let needs = |argument: &str| Refused::Missing {
        action: action.to_owned(),
        argument: argument.to_owned(),
    };
    if action == "settings-secret" {
        let secret = secret.ok_or_else(|| needs("secret"))?;
        let Handed(value) = value.ok_or_else(|| needs("value"))?;
        return Ok(Command::Settings(Settling::Secret {
            secret,
            value: Entered::new(value),
        }));
    }
    if action == "config-set" {
        let key = key.ok_or_else(|| needs("key"))?;
        let Handed(value) = value.ok_or_else(|| needs("value"))?;
        return Ok(Command::ConfigSet(
            Setting::to(&key, &value).agreed(confirm).waiting(wait),
        ));
    }
    let agreement = filled(offer);
    let settling = if action == "settings-set" {
        if values.is_empty() && secrets.is_empty() {
            return Err(needs("values"));
        }
        let secrets = secrets
            .into_iter()
            .map(|(secret, value)| (secret, value.map(|Handed(value)| Entered::new(value))))
            .collect();
        Settling::Set {
            values,
            secrets,
            agreement,
        }
    } else {
        if settings.is_empty() {
            return Err(needs("settings"));
        }
        Settling::Clear {
            settings,
            agreement,
        }
    };
    Ok(Command::Settings(settling))
}
