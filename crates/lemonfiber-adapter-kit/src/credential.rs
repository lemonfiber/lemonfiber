//! The key, or the account, an adapter presents to its upstream, as lemonfiber writes it
//! into the adapter's configuration directory.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub use lemonfiber_contract::adapter::KEY_LIMIT;
use lemonfiber_contract::adapter::{
    minted_email, KEY_MARKS, PASSWORD_MARKS, UPSTREAM_FILE, UPSTREAM_PASSWORD, UPSTREAM_USERNAME,
};

/// Where the key every call presents comes from.
pub trait Holding: Send + Sync {
    /// The key held now.
    ///
    /// # Errors
    ///
    /// Why no key is held, in words that name no part of one.
    fn key(&self) -> Result<String, String>;
}

impl Holding for String {
    fn key(&self) -> Result<String, String> {
        Ok(self.clone())
    }
}

/// The key lemonfiber wrote into one configuration directory, under one field of
/// `upstream.json`: spelled as a key is, or as an email address lemonfiber mints.
#[derive(Debug, Clone)]
pub struct Upstream {
    /// The configuration directory.
    at: PathBuf,
    /// The field of `upstream.json` the key is under.
    field: &'static str,
}

impl Upstream {
    /// The key lemonfiber writes into `configuration` as `field`.
    #[must_use]
    pub fn in_directory(configuration: &Path, field: &'static str) -> Self {
        Self {
            at: configuration.to_path_buf(),
            field,
        }
    }
}

impl Holding for Upstream {
    fn key(&self) -> Result<String, String> {
        let field = self.field;
        let key = part(&mut parts_in(&self.at)?, field)?;
        if spelled_as_a_key(&key) || minted_email(&key) {
            Ok(key)
        } else {
            Err(format!(
                "the {field} in {UPSTREAM_FILE} is not spelled as a key is"
            ))
        }
    }
}

/// An account on an upstream and its password.
#[derive(Clone, PartialEq, Eq)]
pub struct Account {
    /// The account's name.
    pub username: String,
    /// Its password.
    pub password: String,
}

impl std::fmt::Debug for Account {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Account")
            .field("username", &self.username)
            .finish_non_exhaustive()
    }
}

/// Where the account a sign-in uses comes from.
pub trait AccountHolding: Send + Sync {
    /// The account held now.
    ///
    /// # Errors
    ///
    /// Why no account is held, in words that name no part of one.
    fn account(&self) -> Result<Account, String>;
}

impl AccountHolding for Account {
    fn account(&self) -> Result<Account, String> {
        Ok(self.clone())
    }
}

/// The account lemonfiber wrote into one configuration directory, as the username and
/// password of `upstream.json`.
#[derive(Debug, Clone)]
pub struct UpstreamAccount(PathBuf);

impl UpstreamAccount {
    /// The account lemonfiber writes into `configuration`.
    #[must_use]
    pub fn in_directory(configuration: &Path) -> Self {
        Self(configuration.to_path_buf())
    }
}

impl AccountHolding for UpstreamAccount {
    fn account(&self) -> Result<Account, String> {
        let mut parts = parts_in(&self.0)?;
        Ok(Account {
            username: part(&mut parts, UPSTREAM_USERNAME)?,
            password: part(&mut parts, UPSTREAM_PASSWORD)?,
        })
    }
}

/// Each part of the upstream's credential lemonfiber wrote into `configuration`, by name.
fn parts_in(configuration: &Path) -> Result<BTreeMap<String, String>, String> {
    crate::upstream_in(configuration).map_err(|why| {
        if why.kind() == ErrorKind::InvalidData {
            format!("{UPSTREAM_FILE} is not an object of named strings")
        } else {
            format!("{UPSTREAM_FILE} could not be read: {why}")
        }
    })
}

/// The part of `parts` named `name`, taken out of them; none where it is empty.
fn part(parts: &mut BTreeMap<String, String>, name: &str) -> Result<String, String> {
    parts
        .remove(name)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("{UPSTREAM_FILE} names no {name}"))
}

/// Whether `key` is spelled the way a generated key or a minted password is: letters,
/// digits, the marks hex, base64 and a UUID are written in and those of a password, and no
/// longer than [`KEY_LIMIT`].
#[must_use]
pub fn spelled_as_a_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= KEY_LIMIT
        && key.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || KEY_MARKS.contains(&byte)
                || PASSWORD_MARKS.contains(&byte)
        })
}

#[cfg(test)]
mod tests;
