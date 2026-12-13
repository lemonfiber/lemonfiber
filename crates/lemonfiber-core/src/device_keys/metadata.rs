//! The authenticator models a browser's device key may come from, read from the file the
//! FIDO Alliance's Metadata Service publishes, as the operator downloaded it.
//!
//! **Nothing here is fetched.** The operator downloads the file and imports it; the build
//! carries none, and verifying one asks nobody anything: its signature is checked against
//! the one root this build ships for it, under the one name the service signs with.
//!
//! **The signature is checked before anything the file says is read.** A file whose
//! signature does not verify is not read as metadata at all.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine as _;
use ring::signature::{
    UnparsedPublicKey, VerificationAlgorithm, ECDSA_P256_SHA256_FIXED, RSA_PKCS1_2048_8192_SHA256,
};
use serde::Deserialize;
use x509_parser::extensions::GeneralName;
use x509_parser::prelude::{FromDer as _, X509Certificate};

use super::attestation::chain::{self, Dated};
use super::Backing;

/// The name the Metadata Service signs its file under.
pub const SIGNER: &str = "mds.fidoalliance.org";

/// The most an authenticator metadata file may weigh as a request carries it, in bytes:
/// the service's file is a little over eleven megabytes.
pub const LARGEST: usize = 64 * 1024 * 1024;

/// The root the Metadata Service's signing certificate is issued under: `GlobalSign` Root
/// R46, the one root this build ships for authenticator metadata.
pub(crate) const ROOT: &[u8] = include_bytes!("attestation/roots/globalsign-root-r46.der");

/// The latest statuses a model is refused under: withdrawn, or its keys or user
/// verification no longer to be believed.
pub const COMPROMISED: [&str; 5] = [
    "REVOKED",
    "ATTESTATION_KEY_COMPROMISE",
    "USER_VERIFICATION_BYPASS",
    "USER_KEY_REMOTE_COMPROMISE",
    "USER_KEY_PHYSICAL_COMPROMISE",
];

/// Authenticator metadata whose signature verified, as far as a browser's device key
/// needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata {
    /// The file's serial number, which rises with every file the service publishes.
    pub serial: u64,
    /// When the service says it publishes the next one, in whole seconds.
    pub next_update: crate::instant::Instant,
    /// Every authenticator model it lists, by its AAGUID in lower case.
    pub models: BTreeMap<String, Model>,
}

/// One authenticator model as the metadata describes it.
#[derive(Clone, PartialEq, Eq)]
pub struct Model {
    /// The roots an attestation from this model chains to, each a certificate's DER.
    pub roots: Vec<Vec<u8>>,
    /// Whether it is built into the device, attached to it, both or neither.
    pub attachment: Vec<String>,
    /// Its latest status, where the metadata reports one.
    pub status: Option<String>,
}

/// What is said of a model: its attachment and status, and how many roots it names.
impl std::fmt::Debug for Model {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Model")
            .field("roots", &self.roots.len())
            .field("attachment", &self.attachment)
            .field("status", &self.status)
            .finish()
    }
}

/// Why a model may not register a browser's key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unfit {
    /// The metadata gives it neither the `internal` nor the `external` attachment hint, or
    /// gives it both.
    NoAttachment,
    /// Its latest status is one [`COMPROMISED`] names.
    Compromised,
}

impl Model {
    /// Where a key from this model lives, as its attachment hint says.
    ///
    /// # Errors
    ///
    /// [`Unfit`] where its status is compromised or its hint names no one place.
    pub fn backing(&self) -> Result<Backing, Unfit> {
        if self.compromised() {
            return Err(Unfit::Compromised);
        }
        let hinted = |hint: &str| self.attachment.iter().any(|said| said == hint);
        match (hinted("internal"), hinted("external")) {
            (true, false) => Ok(Backing::Platform),
            (false, true) => Ok(Backing::SecurityKey),
            _ => Err(Unfit::NoAttachment),
        }
    }

    /// Whether its latest status is one [`COMPROMISED`] names.
    #[must_use]
    pub fn compromised(&self) -> bool {
        self.status
            .as_deref()
            .is_some_and(|status| COMPROMISED.contains(&status))
    }
}

/// Why a file is not authenticator metadata this stack takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unread {
    /// It is not a signed metadata file at all.
    NotMetadata,
    /// Its signature or its chain to the root does not verify.
    Unverified,
    /// It is signed by a certificate issued to a name other than [`SIGNER`].
    NotTheService,
    /// A certificate in its chain has expired or is not yet valid.
    Dated,
}

/// The header a signed metadata file opens with.
#[derive(Deserialize)]
struct Header {
    /// The signature's algorithm.
    alg: String,
    /// The signing certificate and its chain, each certificate's DER in base64.
    x5c: Vec<String>,
}

/// The part of a metadata file's payload this reads.
#[derive(Deserialize)]
struct Payload {
    /// The serial number.
    no: u64,
    /// The date of the next update, `YYYY-MM-DD`.
    #[serde(rename = "nextUpdate")]
    next_update: String,
    /// Every entry, authenticator models and others alike.
    entries: Vec<Entry>,
}

/// One entry of the payload; only a FIDO2 authenticator's carries an AAGUID.
#[derive(Deserialize)]
struct Entry {
    /// The model's AAGUID.
    aaguid: Option<String>,
    /// What the model's maker says of it.
    #[serde(rename = "metadataStatement")]
    statement: Option<Statement>,
    /// Every status the model has had, the latest first.
    #[serde(rename = "statusReports", default)]
    reports: Vec<Report>,
}

/// The part of a model's statement this reads.
#[derive(Deserialize)]
struct Statement {
    /// Its attestation roots, each a certificate's DER in base64.
    #[serde(rename = "attestationRootCertificates", default)]
    roots: Vec<String>,
    /// Where it is attached.
    #[serde(rename = "attachmentHint", default)]
    attachment: Vec<String>,
}

/// One status report.
#[derive(Deserialize)]
struct Report {
    /// The status.
    status: String,
    /// The day it took effect, `YYYY-MM-DD`.
    #[serde(rename = "effectiveDate", default)]
    effective: String,
}

/// The metadata `file` holds, its signature and chain verified at `now`.
///
/// # Errors
///
/// [`Unread`] naming why it is not metadata this stack takes.
pub fn read(file: &str, now: SystemTime) -> Result<Metadata, Unread> {
    read_under(file, now, ROOT)
}

/// The metadata `file` holds, its signature and chain verified at `now` up to `root`.
pub(crate) fn read_under(file: &str, now: SystemTime, root: &[u8]) -> Result<Metadata, Unread> {
    let mut parts = file.trim().split('.');
    let (Some(header), Some(payload), Some(signature), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(Unread::NotMetadata);
    };
    let read: Header = URL_SAFE_NO_PAD
        .decode(header)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .ok_or(Unread::NotMetadata)?;
    let chain = read
        .x5c
        .iter()
        .map(|certificate| STANDARD.decode(certificate).ok())
        .collect::<Option<Vec<_>>>()
        .ok_or(Unread::NotMetadata)?;
    let signature = URL_SAFE_NO_PAD
        .decode(signature)
        .map_err(|_| Unread::NotMetadata)?;
    let certificates = chain::read(&chain).ok_or(Unread::Unverified)?;
    let (_, anchor) = X509Certificate::from_der(root).map_err(|_| Unread::Unverified)?;
    let below = below_the_root(&certificates, &anchor);
    let signer = below.first().ok_or(Unread::Unverified)?;
    if !named(signer) {
        return Err(Unread::NotTheService);
    }
    if !chain::verified(below, &[root], now, Dated::Every) {
        return Err(if dated(below, now) {
            Unread::Dated
        } else {
            Unread::Unverified
        });
    }
    let algorithm = algorithm(&read.alg).ok_or(Unread::Unverified)?;
    let input = format!("{header}.{payload}");
    UnparsedPublicKey::new(
        algorithm,
        signer.public_key().subject_public_key.data.as_ref(),
    )
    .verify(input.as_bytes(), &signature)
    .map_err(|_| Unread::Unverified)?;
    said(payload).ok_or(Unread::NotMetadata)
}

/// The metadata a file verified when it was imported holds, read without verifying it
/// again: the file kept is the operator's as the device keys are, and is read when a
/// browser registers, long after a certificate it was signed under may have lapsed.
#[must_use]
pub fn read_kept(file: &str) -> Option<Metadata> {
    let mut parts = file.trim().split('.');
    said(parts.nth(1)?)
}

/// What the payload `payload`, in base64url, says.
fn said(payload: &str) -> Option<Metadata> {
    let payload: Payload = URL_SAFE_NO_PAD
        .decode(payload)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())?;
    Some(Metadata {
        serial: payload.no,
        next_update: day(&payload.next_update)?,
        models: payload.entries.into_iter().filter_map(model).collect(),
    })
}

/// The certificates of `certificates` below `root`: a chain carrying an issue of that root
/// under its name and key, as the service's carries one another root signed, ends there.
fn below_the_root<'a, 'b>(
    certificates: &'b [X509Certificate<'a>],
    root: &X509Certificate<'_>,
) -> &'b [X509Certificate<'a>] {
    let at = certificates
        .iter()
        .position(|certificate| {
            certificate.subject().as_raw() == root.subject().as_raw()
                && certificate.public_key().raw == root.public_key().raw
        })
        .unwrap_or(certificates.len());
    certificates.get(..at).unwrap_or_default()
}

/// Whether `signer` is issued to [`SIGNER`] as a name it serves.
fn named(signer: &X509Certificate<'_>) -> bool {
    signer
        .subject_alternative_name()
        .ok()
        .flatten()
        .is_some_and(|names| {
            names.value.general_names.iter().any(|name| {
                matches!(name, GeneralName::DNSName(dns) if dns.eq_ignore_ascii_case(SIGNER))
            })
        })
}

/// Whether a certificate of `certificates` is outside its dates at `now`, or `now` is a
/// moment no certificate can be dated against.
fn dated(certificates: &[X509Certificate<'_>], now: SystemTime) -> bool {
    now.duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_secs()).ok())
        .and_then(|seconds| x509_parser::prelude::ASN1Time::from_timestamp(seconds).ok())
        .is_none_or(|at| {
            certificates
                .iter()
                .any(|certificate| !certificate.validity().is_valid_at(at))
        })
}

/// The verification the header's `alg` names, of the two the service signs with.
fn algorithm(alg: &str) -> Option<&'static dyn VerificationAlgorithm> {
    match alg {
        "RS256" => Some(&RSA_PKCS1_2048_8192_SHA256),
        "ES256" => Some(&ECDSA_P256_SHA256_FIXED),
        _ => None,
    }
}

/// The start of the day `date`, `YYYY-MM-DD`, names, in UTC.
fn day(date: &str) -> Option<crate::instant::Instant> {
    let shaped = date.len() == 10
        && date.char_indices().all(|(at, said)| {
            if at == 4 || at == 7 {
                said == '-'
            } else {
                said.is_ascii_digit()
            }
        });
    shaped
        .then(|| crate::instant::Instant::from_service_text(&format!("{date}T00:00:00Z")))
        .flatten()
}

/// A FIDO2 authenticator model an entry describes, by its AAGUID in lower case, or nothing
/// for any other entry.
fn model(entry: Entry) -> Option<(String, Model)> {
    let aaguid = entry.aaguid?.to_ascii_lowercase();
    let statement = entry.statement?;
    let roots = statement
        .roots
        .iter()
        .filter_map(|root| STANDARD.decode(root).ok())
        .collect();
    Some((
        aaguid,
        Model {
            roots,
            attachment: statement.attachment,
            status: latest(entry.reports),
        },
    ))
}

/// The latest status `reports` give: of those that took effect on the last day any did, a
/// compromised one where there is one, else the first.
fn latest(reports: Vec<Report>) -> Option<String> {
    let last = reports
        .iter()
        .map(|report| report.effective.clone())
        .max()?;
    let mut on_the_day = reports
        .into_iter()
        .filter(|report| report.effective == last)
        .map(|report| report.status);
    let first = on_the_day.next()?;
    let compromised = on_the_day.find(|status| COMPROMISED.contains(&status.as_str()));
    Some(compromised.unwrap_or(first))
}

pub mod kept;

#[cfg(test)]
mod tests;
