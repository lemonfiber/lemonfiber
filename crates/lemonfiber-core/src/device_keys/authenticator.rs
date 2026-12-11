//! The authenticator models a browser's device key may come from, named in a core
//! setting by the AAGUID each model's attestation carries.
//!
//! The build trusts none. Only a model the operator names here may register a browser's
//! key, so an authenticator the operator never chose cannot stand in for the password.

use std::path::Path;

use crate::config::store::Failure;
use crate::settings::Settings;

/// The core setting the trusted models are named in.
pub const SETTING: &str = "LEMONFIBER_DEVICE_KEY_AUTHENTICATORS";

/// What separates one model from the next in the setting.
pub const SEPARATOR: char = ',';

/// What a device key's maker begins with where it is an authenticator model, so the
/// listing tells it from an app.
pub const PREFIX: &str = "authenticator:";

/// The hex digits in each hyphen-separated group of an AAGUID.
const GROUPS: [usize; 5] = [8, 4, 4, 4, 12];

/// The model `written` names, in lower case, or nothing where it is no AAGUID: 32
/// hexadecimal digits in groups of 8, 4, 4, 4 and 12 joined by hyphens.
#[must_use]
pub fn read(written: &str) -> Option<String> {
    let groups: Vec<&str> = written.split('-').collect();
    let every = groups.len() == GROUPS.len()
        && groups.iter().zip(GROUPS).all(|(group, digits)| {
            group.len() == digits && group.chars().all(|digit| digit.is_ascii_hexdigit())
        });
    every.then(|| written.to_ascii_lowercase())
}

/// The model `model` as a device key's maker is written.
#[must_use]
pub fn maker(model: &str) -> String {
    format!("{PREFIX}{model}")
}

/// Every model `value` names, and every word in it that names none.
#[must_use]
pub fn read_all(value: &str) -> (Vec<String>, Vec<String>) {
    let mut named = Vec::new();
    let mut wrong = Vec::new();
    for word in value.split(SEPARATOR).map(str::trim) {
        match read(word) {
            Some(model) => named.push(model),
            None => wrong.push(word.to_owned()),
        }
    }
    (named, wrong)
}

/// Every model this stack trusts now, as the settings store at `settings` holds them.
///
/// # Errors
///
/// The [`Failure`] reading the settings store, where it holds something that cannot be
/// read: which models the operator added cannot then be said.
pub fn trusted(settings: Option<&Path>) -> Result<Vec<String>, Failure> {
    let held = settings.map(Settings::at).transpose()?;
    Ok(held
        .as_ref()
        .and_then(|held| held.value(SETTING))
        .map(|value| read_all(value).0)
        .unwrap_or_default())
}

#[cfg(test)]
mod tests;
