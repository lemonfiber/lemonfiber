//! What every adapter answers beside the capabilities it serves, and a capability as an
//! adapter kit serves it.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::wire::{Answer, Kind};
use crate::{Offers, Refusal, Spoken};

/// The file in an adapter's configuration directory the core writes the plugin's key to.
pub const KEY_FILE: &str = "lemonfiber.key";

/// The file in an adapter's configuration directory the core writes the request gate's
/// keys on that adapter to, one to a line: each admitted on the operations a curator
/// answers the gate, and on no other.
pub const REQUEST_KEY_FILE: &str = "request.key";

/// The file in an adapter's configuration directory the core writes the key it sends the
/// core what happened with to, readable by the adapter's user alone.
pub const EVENTS_KEY_FILE: &str = "events.key";

/// The file in an adapter's configuration directory the core writes its upstream's
/// credential to, as a JSON object of named strings.
pub const UPSTREAM_FILE: &str = "upstream.json";

/// The part of an upstream's credential naming the account it signs in as.
pub const UPSTREAM_USERNAME: &str = "username";

/// The part of an upstream's credential holding that account's password.
pub const UPSTREAM_PASSWORD: &str = "password";

/// The longest key taken. Every service makes one well under a hundred characters long;
/// this is room to spare and still a bound.
pub const KEY_LIMIT: usize = 256;

/// The marks a generated key may hold beside letters and digits: hex has none, base64 has
/// `+`, `/` and `=`, and a UUID or a hand-made key has `-`, `_` and `.`.
pub const KEY_MARKS: &[u8] = b"-_.+/=";

/// The marks a password lemonfiber mints holds beside letters and digits, at least one of
/// them in every password.
pub const PASSWORD_MARKS: &[u8] = b"-_.~";

/// How many lowercase hexadecimal characters a key lemonfiber mints holds.
pub const MINTED_HEX: usize = 32;

/// The domain no address can be reached at, which every email address lemonfiber mints
/// is under, after the plugin's id.
pub const MINTED_DOMAIN: &str = ".invalid";

/// Whether `value` is spelled as an email address lemonfiber mints: a key of
/// [`MINTED_HEX`] lowercase hexadecimal characters, `@`, a plugin's id, and
/// [`MINTED_DOMAIN`].
#[must_use]
pub fn minted_email(value: &str) -> bool {
    let Some((key, domain)) = value.split_once('@') else {
        return false;
    };
    let plugin = domain.strip_suffix(MINTED_DOMAIN).unwrap_or_default();
    key.len() == MINTED_HEX
        && key
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        && !plugin.is_empty()
        && plugin
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// What every adapter answers under, beside the capabilities it serves.
pub const ADAPTER: &str = "adapter";

/// The major of what every adapter answers.
pub const MAJOR: u32 = 1;

/// Where an adapter says what it is.
#[must_use]
pub fn about_path() -> String {
    crate::path(ADAPTER, MAJOR, "about")
}

/// Where an adapter says whether its upstream answers.
#[must_use]
pub fn ready_path() -> String {
    crate::path(ADAPTER, MAJOR, "ready")
}

/// What an adapter says it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct About {
    /// Each contract it speaks, exactly as its manifest names it: `capability@major`, or
    /// `capability@major.minor` where it declares a minor.
    pub speaks: Vec<String>,
    /// What it offers of each of them, exactly as its manifest says.
    #[serde(default)]
    pub offers: Offers,
    /// The upstream it fronts, as its project names itself.
    pub upstream: String,
    /// Every upstream release it supports.
    pub releases: Vec<Release>,
}

/// One upstream release an adapter supports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Release {
    /// The release, as upstream numbers it.
    pub version: String,
    /// The digest of the image its recordings were taken from.
    pub digest: String,
}

/// What an adapter states of itself, once: all it says it is, and what it refuses whatever
/// is asked, follow from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    /// Each contract it speaks.
    pub speaks: &'static [Spoken],
    /// The upstream it fronts, as its project names itself.
    pub upstream: &'static str,
    /// Every upstream release it supports.
    pub releases: Vec<Release>,
}

impl Statement {
    /// What the adapter says it is.
    #[must_use]
    pub fn about(&self) -> About {
        About {
            speaks: self.speaks.iter().map(Spoken::declared).collect(),
            offers: self
                .speaks
                .iter()
                .map(|spoken| (spoken.contract(), spoken.offered()))
                .collect(),
            upstream: self.upstream.to_owned(),
            releases: self.releases.clone(),
        }
    }

    /// The refusal of `operation` of `capability`'s `major`, where the adapter is not asked it:
    /// as not known where it came at a minor above the one the adapter declares, whatever the
    /// adapter would answer, unless the adapter names it as answered ahead of that minor; and
    /// as not offered, with why, where the adapter withholds it.
    #[must_use]
    pub fn refusal(&self, capability: &str, major: u32, operation: &str) -> Option<Refusal> {
        let spoken = self
            .speaks
            .iter()
            .find(|spoken| spoken.capability == capability && spoken.major == major)?;
        if spoken.predates(operation) {
            return Some(Refusal::not_known(operation));
        }
        spoken
            .withholds(operation)
            .map(|why| Refusal::new(Kind::Unsupported, why))
    }
}

/// What a served call comes to.
pub type Answering = Pin<Box<dyn Future<Output = Result<Answer, Refusal>> + Send>>;

/// Serving one call: the operation and what it was asked with.
type Dispatching = dyn Fn(String, Vec<u8>) -> Answering + Send + Sync;

/// One capability's contract, served from an adapter's implementation of its ports.
#[derive(Clone)]
pub struct Served {
    /// The capability.
    pub capability: &'static str,
    /// The major served.
    pub major: u32,
    dispatching: Arc<Dispatching>,
}

impl std::fmt::Debug for Served {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Served")
            .field("capability", &self.capability)
            .field("major", &self.major)
            .finish_non_exhaustive()
    }
}

impl Served {
    /// `capability`'s `major`, each call served by `dispatching`.
    #[must_use]
    pub fn new(
        capability: &'static str,
        major: u32,
        dispatching: impl Fn(String, Vec<u8>) -> Answering + Send + Sync + 'static,
    ) -> Self {
        Self {
            capability,
            major,
            dispatching: Arc::new(dispatching),
        }
    }

    /// What it speaks, as `capability@major`.
    #[must_use]
    pub fn spoken(&self) -> String {
        crate::spoken(self.capability, self.major)
    }

    /// Serve `operation`, asked with `body`.
    ///
    /// # Errors
    ///
    /// The refusal the operation answered with.
    pub async fn dispatch(&self, operation: &str, body: Vec<u8>) -> Result<Answer, Refusal> {
        (self.dispatching)(operation.to_owned(), body).await
    }
}

#[cfg(test)]
mod tests;
