//! The phones and browsers that asked to be woken when this stack has something to say.
//!
//! A phone that cannot hold the stream while it is closed registers an endpoint its
//! `UnifiedPush` distributor gave it, with a `WebPush` key pair it made; a browser registers
//! the subscription its vendor's push service gave it, which only the operator's
//! `LEMONFIBER_BROWSER_PUSH` lets through. On every alert's onset and resolution the core
//! sends that endpoint a message encrypted to it and signed with the stack's own key pair,
//! saying only that the stack has something to say and the id it confirms the wake by. The
//! phone or the browser then reads what that wake was sent to say from the stack itself, so
//! the push service learns when a stack spoke and never what it said.
//!
//! **The record holds a secret.** `auth` is kept private beside the configuration, and is
//! never answered with, journaled or printed.
//!
//! **So does the address.** Whoever holds the whole address can wake the phone, so once it
//! is registered no answer carries it: an endpoint is named by the host it reaches and a
//! fingerprint of the whole, which tells two phones woken through one distributor apart.

mod request;
pub mod run;
pub(crate) mod telling;
mod vapid;
mod waking;
pub(crate) mod woken;

use serde::{Deserialize, Serialize};

use crate::alert::Outside;
use crate::error::Code;
use crate::error::codes::push::{
    BROWSER_PUSH_OFF, NO_WAKE_TO_READ, NOT_A_PUSH_NAME, PUSH_KEYS_UNREADABLE, PUSH_NAME_TAKEN,
    PUSH_NOT_HTTPS, PUSH_NOT_REGISTERED,
};

pub(crate) use crate::config::paths::PUSH_ENDPOINTS as FILE;

/// Every refusal registering, listing or removing a push endpoint, or reading a wake,
/// answers with.
pub const REFUSALS: [Code; 7] = [
    NOT_A_PUSH_NAME,
    PUSH_NAME_TAKEN,
    PUSH_NOT_HTTPS,
    PUSH_KEYS_UNREADABLE,
    PUSH_NOT_REGISTERED,
    BROWSER_PUSH_OFF,
    NO_WAKE_TO_READ,
];

/// The domains the push services browser vendors run are under: a wake sent through one
/// leaves the self-hosted posture through that vendor.
pub const BROWSER_VENDORS: [&str; 4] = [
    "fcm.googleapis.com",
    "push.services.mozilla.com",
    "push.apple.com",
    "notify.windows.com",
];

/// Whether `endpoint` is reached through a push service a browser vendor runs: its host,
/// lower-cased by the parser and read without a trailing dot, is a vendor's domain or a
/// name under one.
#[must_use]
pub fn is_a_browsers(endpoint: &str) -> bool {
    let host = host_of(endpoint);
    let host = host.trim_end_matches('.');
    BROWSER_VENDORS.iter().any(|vendor| {
        host.strip_suffix(vendor)
            .is_some_and(|under| under.is_empty() || under.ends_with('.'))
    })
}

/// The host an `https` endpoint is registered at, where it is reached by an ASCII name:
/// never an IP address, an internationalised label or an empty one, a trailing dot's
/// among them. The parser has already lower-cased it.
#[must_use]
pub(crate) fn named_host(endpoint: &str) -> Option<String> {
    let url = url::Url::parse(endpoint)
        .ok()
        .filter(|url| url.scheme() == "https")?;
    let Some(url::Host::Domain(host)) = url.host() else {
        return None;
    };
    host.split('.')
        .all(|label| !label.is_empty() && !label.starts_with("xn--"))
        .then(|| host.to_owned())
}

/// How many bytes of the SHA-256 of an address its fingerprint is: sixteen hexadecimal
/// digits.
const FINGERPRINT_BYTES: usize = 8;

/// The host an address reaches, which is all an answer says of where it is.
#[must_use]
pub fn host_of(endpoint: &str) -> String {
    url::Url::parse(endpoint)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_default()
}

/// An address as every answer that names it says it: its host, and its fingerprint
/// beside it.
#[must_use]
pub fn named(host: &str, fingerprint: &str) -> String {
    format!("{host} ({fingerprint})")
}

/// The first bytes of the SHA-256 of the whole address, in lower-case hex.
#[must_use]
pub fn fingerprint_of(endpoint: &str) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, endpoint.as_bytes());
    crate::secret::render(digest.as_ref().get(..FINGERPRINT_BYTES).unwrap_or_default())
}

/// One endpoint as it is kept.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// What it is called.
    pub name: String,
    /// The `https` address its distributor gave.
    pub endpoint: String,
    /// The phone's `WebPush` public key, in base64url.
    pub p256dh: String,
    /// The phone's `WebPush` secret, in base64url.
    pub auth: String,
    /// When it was registered.
    #[serde(deserialize_with = "crate::instant::kept")]
    pub registered: crate::instant::Instant,
    /// What each message it is owed is to say, oldest first, at most as many as a
    /// returning stream replays alerts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub owing: Vec<Saying>,
    /// The member whose own phone it is, by their account's id; the operator's where none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Each wake sent and not yet confirmed by the phone, by the id it carried.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wakes: Vec<String>,
    /// Its newest delivery.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<crate::model::Delivery>,
    /// Every failed delivery since its last confirmed one, newest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failures: Vec<crate::model::Delivery>,
    /// When the phone last confirmed a wake, in seconds since the Unix epoch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proven: Option<u64>,
    /// What each wake sent to it said, newest last, by the id it carried.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<Said>,
}

/// What one wake is to say, in the words every other delivery of the same news carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saying {
    /// What it is titled with.
    pub title: String,
    /// What it says.
    pub says: Outside,
}

/// What one wake said, by the id it carried, and when it was sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    /// The id the wake carried.
    pub id: String,
    /// What it was titled with.
    pub title: String,
    /// What it said.
    pub says: Outside,
    /// When it was sent, in seconds since the Unix epoch.
    pub at: u64,
}

/// Every endpoint this machine keeps, and which alerts have woken them.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    /// In the order they were registered.
    #[serde(default)]
    pub endpoints: Vec<Record>,
    /// Each alert already sent, by what names it and which way it went; nothing until the
    /// first reading with an endpoint standing, so what was said before is not sent.
    #[serde(default)]
    pub told: Option<Vec<String>>,
}

/// A push endpoint registered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "RegisteredPushEndpoint")]
pub struct Registered {
    /// The name it was registered under.
    pub name: String,
    /// The host the address its distributor gave reaches.
    pub host: String,
    /// The first sixteen lower-case hexadecimal digits of the SHA-256 of that address.
    pub fingerprint: String,
    /// When it was registered.
    pub registered: crate::instant::Instant,
    /// What waking it costs, where it is reached through a push service a browser vendor
    /// runs.
    pub note: Option<String>,
    /// Whether this was a rehearsal: what registering would come to, with nothing kept.
    pub rehearsed: bool,
}

/// The public half of the key pair every wake this stack sends is signed with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PushKey")]
pub struct PushKey {
    /// An uncompressed P-256 point, in base64url, as a browser subscribes with it.
    pub public_key: String,
}

/// What one wake was sent to say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "WakeReport")]
pub struct Wake {
    /// The id the wake carried.
    pub id: String,
    /// What it was titled with.
    pub title: String,
    /// What it said, in the words every other delivery of the same news carries.
    pub says: String,
    /// When it was sent.
    pub sent: crate::instant::Instant,
}

/// One push endpoint as the listing shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "ListedPushEndpoint")]
pub struct Listed {
    /// The name it was registered under.
    pub name: String,
    /// The host the address its distributor gave reaches.
    pub host: String,
    /// The first sixteen lower-case hexadecimal digits of the SHA-256 of that address.
    pub fingerprint: String,
    /// When it was registered.
    pub registered: crate::instant::Instant,
}

/// Every push endpoint, and what became of a removal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PushEndpointListing")]
pub struct Listing {
    /// In the order they were registered.
    pub endpoints: Vec<Listed>,
    /// The endpoint this request removed, where it removed one.
    pub removed: Option<String>,
    /// Whether this was a rehearsal: what removing would come to, with nothing removed.
    pub rehearsed: bool,
}

impl Listed {
    /// Its address as every answer that names it says it: the host, and the fingerprint
    /// beside it.
    #[must_use]
    pub fn address(&self) -> String {
        named(&self.host, &self.fingerprint)
    }
}

impl From<&Record> for Listed {
    fn from(record: &Record) -> Self {
        Self {
            name: record.name.clone(),
            host: host_of(&record.endpoint),
            fingerprint: fingerprint_of(&record.endpoint),
            registered: record.registered,
        }
    }
}

#[cfg(test)]
mod tests;
