//! What comes back as the backup has it though it was changed since, and is named.

use std::collections::BTreeMap;

use super::{Compared, Named, Unread, Was};
use crate::config::env::EnvFile;
use crate::config::{exposed_from_env, reads_as_on, store, LAN_BIND_KEY, MEMBER_KEYS_KEY};
use crate::instant::Instant;
use crate::project::entry::{HOUSEHOLD, LOOPBACK};
use crate::settings::Secrets;

/// The settings each of `now` and `then` holds.
fn settings(now: Option<&[u8]>, then: &[u8]) -> Result<(Option<EnvFile>, EnvFile), Unread> {
    let then = text(then).map_err(Unread::Then)?;
    let now = now.map(text).transpose().map_err(Unread::Now)?;
    Ok((now.map(EnvFile::parse), EnvFile::parse(then)))
}

/// `bytes` as text, or why they are none.
fn text(bytes: &[u8]) -> Result<&str, String> {
    std::str::from_utf8(bytes).map_err(|why| why.to_string())
}

/// Each of `then` that `now` holds otherwise or not at all, by name.
fn differing(then: BTreeMap<String, String>, now: Option<&BTreeMap<String, String>>) -> Compared {
    let was = |name: &str, value: &str| match now {
        None => Some(Was::Untold),
        Some(now) => match now.get(name) {
            None => Some(Was::Removed),
            Some(held) if held != value => Some(Was::Changed),
            Some(_) => None,
        },
    };
    let names = then.into_iter().filter_map(|(name, value)| {
        let was = was(&name, &value)?;
        Some(Named { name, was })
    });
    Compared {
        names: names.collect(),
        ..Compared::default()
    }
}

/// Each setting of `file` that is never shown, and is set.
fn kept_secret(file: &EnvFile) -> BTreeMap<String, String> {
    store::shown(file)
        .into_iter()
        .filter(|one| one.secret && !one.value.is_empty())
        .filter_map(|one| {
            let value = file.get(&one.key)?.to_owned();
            Some((one.key, value))
        })
        .collect()
}

/// The passwords and keys in lemonfiber's settings.
pub(super) fn credentials(now: Option<&[u8]>, then: &[u8], _: Instant) -> Result<Compared, Unread> {
    let (now, then) = settings(now, then)?;
    let now = now.as_ref().map(kept_secret);
    Ok(differing(kept_secret(&then), now.as_ref()))
}

/// The passwords and keys lemonfiber holds apart from its settings.
pub(super) fn secrets(now: Option<&[u8]>, then: &[u8], _: Instant) -> Result<Compared, Unread> {
    let read = |bytes: &[u8]| -> Result<BTreeMap<String, String>, String> {
        let held: Secrets = serde_json::from_slice(bytes).map_err(|why| why.to_string())?;
        let named = held.names().filter_map(|name| {
            let value = held.value(name)?;
            Some((name.to_owned(), value.to_owned()))
        });
        Ok(named.collect())
    };
    let then = read(then).map_err(Unread::Then)?;
    let now = now.map(read).transpose().map_err(Unread::Now)?;
    Ok(differing(then, now.as_ref()))
}

/// What `file` opens: each service written down as deliberately reachable, members minting keys
/// of their own, and the address the household is served on where it is more than this machine.
fn opened(file: &EnvFile) -> BTreeMap<String, String> {
    let mut opened: BTreeMap<String, String> = exposed_from_env(file)
        .into_iter()
        .map(|(service, _)| (service, String::new()))
        .collect();
    if file.get(MEMBER_KEYS_KEY).is_some_and(reads_as_on) {
        opened.insert(MEMBER_KEYS_KEY.to_owned(), String::new());
    }
    let at = household(file);
    if at != LOOPBACK {
        opened.insert(LAN_BIND_KEY.to_owned(), at);
    }
    opened
}

/// The address `file` serves the household on.
fn household(file: &EnvFile) -> String {
    let set = file.get(LAN_BIND_KEY).map(str::trim);
    let set = set.filter(|set| !set.is_empty()).unwrap_or(HOUSEHOLD);
    set.to_owned()
}

/// Each setting that opens something which is not open now.
pub(super) fn exposure(now: Option<&[u8]>, then: &[u8], _: Instant) -> Result<Compared, Unread> {
    let (now, then) = settings(now, then)?;
    let now = now.as_ref().map(opened);
    let mut compared = differing(opened(&then), now.as_ref());
    let is_everywhere = now
        .as_ref()
        .and_then(|now| now.get(LAN_BIND_KEY))
        .is_some_and(|at| at == HOUSEHOLD);
    if is_everywhere {
        compared.names.retain(|one| one.name != LAN_BIND_KEY);
    }
    Ok(compared)
}

/// The certificate phones were paired with.
pub(super) fn certificate(now: Option<&[u8]>, then: &[u8], _: Instant) -> Result<Compared, Unread> {
    let then = text(then).map_err(Unread::Then)?;
    let now = now.map(text).transpose().map_err(Unread::Now)?;
    Ok(Compared {
        unnamed: usize::from(now != Some(then)),
        ..Compared::default()
    })
}

#[cfg(test)]
mod tests;
