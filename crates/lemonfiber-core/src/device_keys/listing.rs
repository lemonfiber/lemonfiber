//! What registering a device key answers with, what the listing of them says, and the
//! challenge a phone or a browser is handed, and the authenticator metadata kept.

use serde::{Deserialize, Serialize};

use super::{Backing, Record};

/// A device key registered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "RegisteredDeviceKey")]
pub struct Registered {
    /// The name it was registered under.
    pub name: String,
    /// The SHA-256 of its public half's `SubjectPublicKeyInfo`, in lower-case hex.
    pub fingerprint: String,
    /// Where it lives, as its attestation says.
    pub backing: Backing,
    /// What made it: the app, as `LEMONFIBER_DEVICE_KEY_APPS` spells an identity, or the
    /// authenticator model, as `authenticator:` and its AAGUID.
    pub app: String,
    /// When it was registered.
    pub registered: crate::instant::Instant,
}

/// One device key as the listing shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "ListedDeviceKey")]
pub struct Listed {
    /// The name it was registered under.
    pub name: String,
    /// The SHA-256 of its public half's `SubjectPublicKeyInfo`, in lower-case hex.
    pub fingerprint: String,
    /// Where it lives, as its attestation said.
    pub backing: Backing,
    /// What made it: the app, or the authenticator model as `authenticator:` and its
    /// AAGUID.
    pub app: String,
    /// When it was registered.
    pub registered: crate::instant::Instant,
    /// When it last proved a mint, where it has.
    pub used: Option<crate::instant::Instant>,
    /// When it was revoked, where it has been.
    pub revoked: Option<crate::instant::Instant>,
    /// The credential id a browser asks its authenticator for it by, in base64url, where
    /// a browser registered it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credential: Option<String>,
}

/// The authenticator metadata kept, as the listing names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "DeviceKeyMetadata")]
pub struct Held {
    /// The serial number the file gives itself.
    pub serial: u64,
    /// When the file says the next one is published.
    #[serde(deserialize_with = "crate::instant::kept")]
    pub next_update: crate::instant::Instant,
    /// When it was imported.
    #[serde(deserialize_with = "crate::instant::kept")]
    pub imported: crate::instant::Instant,
}

/// Authenticator metadata imported, and the device keys the import revoked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "DeviceKeyMetadataImported")]
pub struct Imported {
    /// The serial number the file gives itself.
    pub serial: u64,
    /// When the file says the next one is published.
    pub next_update: crate::instant::Instant,
    /// When it was imported.
    pub imported: crate::instant::Instant,
    /// The device keys it revoked, by name, each made by a model it says is revoked or
    /// compromised.
    pub revoked: Vec<String>,
    /// Whether this was a rehearsal: what importing would come to, with nothing kept or
    /// revoked.
    pub rehearsed: bool,
}

/// Every device key this machine has registered, and what became of a revoke.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "DeviceKeyListing")]
pub struct Listing {
    /// In the order they were registered.
    pub keys: Vec<Listed>,
    /// The device key this request revoked, where it revoked one.
    pub revoked: Option<String>,
    /// Whether this was a rehearsal: what revoking would come to, with nothing revoked.
    pub rehearsed: bool,
    /// The authenticator metadata kept, left out where none is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Held>,
}

/// A challenge, as the phone is handed it to sign.
#[derive(Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "DeviceChallenge")]
pub struct Challenged {
    /// The challenge, in base64url, signed as it is written here.
    pub challenge: String,
    /// When it stops standing, one minute after it was issued.
    pub expires: crate::instant::Instant,
}

/// What is said of a challenge: when it lapses, and not the challenge.
impl std::fmt::Debug for Challenged {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Challenged")
            .field("expires", &self.expires)
            .finish_non_exhaustive()
    }
}

impl From<&Record> for Listed {
    fn from(record: &Record) -> Self {
        Self {
            name: record.name.clone(),
            fingerprint: record.fingerprint.clone(),
            backing: record.backing,
            app: record.app.clone(),
            registered: record.registered,
            used: record.used,
            revoked: record.revoked,
            credential: record
                .browser
                .as_ref()
                .map(|browser| browser.credential.clone()),
        }
    }
}

impl From<&Record> for Registered {
    fn from(record: &Record) -> Self {
        Self {
            name: record.name.clone(),
            fingerprint: record.fingerprint.clone(),
            backing: record.backing,
            app: record.app.clone(),
            registered: record.registered,
        }
    }
}
