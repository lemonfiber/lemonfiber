//! What an example keeps of the settings that only open hosts to a service.
//!
//! The settings read lists one for each feature a service of the stack reaches outside
//! the machine for, all of one shape. An example keeps a fixed few of them, so it stays
//! one size as the stack's services open more.

use lemonfiber_manifest::container::egressed::FIELD;
use serde_json::Value;

use crate::record::KEPT;

/// `envelope` with the settings it lists that only open hosts cut to the first [`KEPT`].
pub(crate) fn abridged(envelope: &mut Value) {
    let Some(settings) = envelope
        .pointer_mut("/data/settings")
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    let mut opening = 0;
    settings.retain(|setting| {
        opening += usize::from(only_opens(setting));
        !only_opens(setting) || opening <= KEPT
    });
}

/// Whether every service reading `setting` reads it to have hosts opened to it.
fn only_opens(setting: &Value) -> bool {
    setting
        .get("readers")
        .and_then(Value::as_array)
        .is_some_and(|readers| {
            !readers.is_empty()
                && readers
                    .iter()
                    .all(|one| one.get("variable").and_then(Value::as_str) == Some(FIELD))
        })
}

#[cfg(test)]
mod tests;
