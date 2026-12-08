//! A Sigstore keyless attestation of an image, checked against the identity named for it.
//!
//! An attestation is a Sigstore bundle: a DSSE envelope around an in-toto statement,
//! signed by a short-lived certificate Fulcio issued to an OIDC identity, and entered in
//! Rekor's transparency log. It holds for an image and an identity where the certificate
//! chains to a Fulcio authority in the trusted root, names exactly that issuer and that
//! subject and was valid when the log took the entry, the envelope's signature is the
//! certificate's, the statement is about this digest, and the log signed an entry for
//! this envelope under a key in the trusted root.

use std::fmt::Write as _;

use base64::Engine as _;
use ring::signature::{
    UnparsedPublicKey, VerificationAlgorithm, ECDSA_P256_SHA256_ASN1, ECDSA_P384_SHA384_ASN1,
    ED25519,
};
use serde::Deserialize;
use x509_parser::oid_registry::{Oid, OID_EC_P256, OID_NIST_EC_P384, OID_SIG_ED25519};
use x509_parser::prelude::{FromDer, X509Certificate};
use x509_parser::x509::SubjectPublicKeyInfo;

use identified::named;
use logged::logged;

pub use answering::{attested_by, certified_by, Identity};

mod answering;
mod identified;
mod logged;
mod signed;

/// Sigstore's public-good trust root: the Fulcio authorities and the Rekor logs.
const TRUSTED_ROOT: &str = include_str!("keyless/trusted_root.json");

/// The media type a Sigstore bundle names, before its version.
const BUNDLE: &str = "application/vnd.dev.sigstore.bundle";

/// The payload type of a DSSE envelope around an in-toto statement.
const IN_TOTO: &str = "application/vnd.in-toto+json";

/// The statement types an attestation's payload may be.
const STATEMENTS: [&str; 2] = [
    "https://in-toto.io/Statement/v1",
    "https://in-toto.io/Statement/v0.1",
];

/// The Fulcio extension naming the OIDC issuer as a DER `UTF8String`.
const ISSUER_V2: &str = "1.3.6.1.4.1.57264.1.8";

/// The Fulcio extension naming the OIDC issuer as raw text, which older certificates carry.
const ISSUER_V1: &str = "1.3.6.1.4.1.57264.1.1";

/// The Fulcio extension naming the source repository the build ran in, as a DER
/// `UTF8String`.
const SOURCE_REPOSITORY: &str = "1.3.6.1.4.1.57264.1.12";

/// The kind and version of the log entry a DSSE envelope is entered as.
const ENTRY: (&str, &str) = ("dsse", "0.0.1");

/// What a bundle carries, as far as this reads it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bundle {
    media_type: String,
    verification_material: Material,
    dsse_envelope: Envelope,
}

/// The certificate and the log entries a bundle carries.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Material {
    certificate: Raw,
    tlog_entries: Vec<LogEntry>,
}

/// DER bytes, base64 as a bundle and a trust root carry them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Raw {
    raw_bytes: String,
}

/// One entry of the transparency log.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LogEntry {
    log_index: String,
    log_id: LogId,
    kind_version: KindVersion,
    integrated_time: String,
    inclusion_promise: Option<Promise>,
    canonicalized_body: String,
}

/// Which log an entry is in, by the digest of that log's key.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LogId {
    key_id: String,
}

/// What kind of entry the log holds.
#[derive(Deserialize)]
struct KindVersion {
    kind: String,
    version: String,
}

/// The log's signature over the entry it took.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Promise {
    signed_entry_timestamp: String,
}

/// A DSSE envelope.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Envelope {
    payload: String,
    payload_type: String,
    signatures: Vec<Signature>,
}

/// One signature over an envelope.
#[derive(Deserialize)]
struct Signature {
    sig: String,
}

/// The trust root, as far as this reads it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Root {
    tlogs: Vec<Log>,
    certificate_authorities: Vec<Authority>,
}

/// One transparency log the root trusts.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Log {
    log_id: LogId,
    public_key: LogKey,
}

/// A log's key and when the root trusts it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LogKey {
    raw_bytes: String,
    valid_for: Window,
}

/// One certificate authority the root trusts.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Authority {
    cert_chain: Chain,
    valid_for: Window,
}

/// An authority's chain, the issuing certificate first and the root last.
#[derive(Deserialize)]
struct Chain {
    certificates: Vec<Raw>,
}

/// When something in the root is trusted.
#[derive(Deserialize)]
struct Window {
    start: String,
    end: Option<String>,
}

impl Window {
    /// Whether `at`, in seconds since the epoch, is inside this window.
    fn holds(&self, at: i64) -> bool {
        let second = |text: &str| {
            text.parse::<jiff::Timestamp>()
                .ok()
                .map(jiff::Timestamp::as_second)
        };
        second(&self.start).is_some_and(|start| start <= at)
            && self
                .end
                .as_deref()
                .is_none_or(|end| second(end).is_some_and(|end| at <= end))
    }
}

/// Whether `bundle` attests the image at `digest` as signed by `identity`, under
/// Sigstore's public-good trust root.
///
/// # Errors
///
/// Why it does not, where it does not.
fn attested(bundle: &str, digest: &str, identity: &Identity) -> Result<(), String> {
    attested_under(&trusted()?, bundle, digest, identity)
}

/// Sigstore's public-good trust root, read.
fn trusted() -> Result<Root, String> {
    root_of(TRUSTED_ROOT)
}

/// The trust root `text` holds, read.
fn root_of(text: &str) -> Result<Root, String> {
    serde_json::from_str(text).map_err(|why| format!("the trusted root is not readable ({why})"))
}

/// The same, under `root`.
fn attested_under(
    root: &Root,
    bundle: &str,
    digest: &str,
    identity: &Identity,
) -> Result<(), String> {
    let bundle: Bundle = serde_json::from_str(bundle)
        .map_err(|why| format!("the attestation is not a Sigstore bundle ({why})"))?;
    if !bundle.media_type.starts_with(BUNDLE) {
        return Err(format!(
            "the attestation is a {} rather than a Sigstore bundle",
            bundle.media_type
        ));
    }
    let leaf = decoded(&bundle.verification_material.certificate.raw_bytes)
        .ok_or("its certificate is not base64")?;
    let (_, certificate) = X509Certificate::from_der(&leaf)
        .map_err(|why| format!("its certificate is not readable ({why})"))?;
    let entry = bundle
        .verification_material
        .tlog_entries
        .first()
        .ok_or("it carries no entry of the transparency log")?;
    let at: i64 = entry
        .integrated_time
        .parse()
        .map_err(|_| "its log entry names no time it was taken".to_owned())?;

    chained(root, &certificate, at)?;
    named(&certificate, identity)?;
    let (payload, signature) = enveloped(&bundle.dsse_envelope, &certificate)?;
    about(&payload, digest)?;
    logged(root, entry, at, (&payload, &signature, &leaf))
}

/// Whether `certificate` chains to an authority the root trusted at `at`, and was itself
/// valid then.
fn chained(root: &Root, certificate: &X509Certificate<'_>, at: i64) -> Result<(), String> {
    let validity = certificate.validity();
    if at < validity.not_before.timestamp() || validity.not_after.timestamp() < at {
        return Err("its certificate was not valid when the log took the entry".to_owned());
    }
    let issued = root
        .certificate_authorities
        .iter()
        .filter(|authority| authority.valid_for.holds(at))
        .any(|authority| issued_under(&authority.cert_chain, certificate));
    if issued {
        Ok(())
    } else {
        Err(
            "its certificate was not issued by a Fulcio authority the trusted root names"
                .to_owned(),
        )
    }
}

/// Whether `certificate` was signed by the first of `chain`, and each of `chain` by the
/// next, the last by itself.
fn issued_under(chain: &Chain, certificate: &X509Certificate<'_>) -> bool {
    let held: Vec<Vec<u8>> = chain
        .certificates
        .iter()
        .filter_map(|one| decoded(&one.raw_bytes))
        .collect();
    if held.is_empty() || held.len() != chain.certificates.len() {
        return false;
    }
    let read: Vec<X509Certificate<'_>> = held
        .iter()
        .filter_map(|der| X509Certificate::from_der(der).ok().map(|(_, one)| one))
        .collect();
    if read.len() != held.len() {
        return false;
    }
    let mut signed = certificate;
    for issuer in &read {
        if signed.issuer().as_raw() != issuer.subject().as_raw()
            || !crate::certificate::signature::signed_by(signed, issuer.public_key())
        {
            return false;
        }
        signed = issuer;
    }
    crate::certificate::signature::signed_by(signed, signed.public_key())
}

/// The envelope's payload and signature, where the signature is the certificate's over
/// the envelope's pre-authentication encoding.
fn enveloped(
    envelope: &Envelope,
    certificate: &X509Certificate<'_>,
) -> Result<(Vec<u8>, String), String> {
    if envelope.payload_type != IN_TOTO {
        return Err(format!(
            "its envelope carries {} rather than an in-toto statement",
            envelope.payload_type
        ));
    }
    let payload = decoded(&envelope.payload).ok_or("its envelope's payload is not base64")?;
    let [signature] = envelope.signatures.as_slice() else {
        return Err("its envelope carries other than one signature".to_owned());
    };
    let signed = decoded(&signature.sig).ok_or("its envelope's signature is not base64")?;
    let mut encoded = format!(
        "DSSEv1 {} {} {} ",
        envelope.payload_type.len(),
        envelope.payload_type,
        payload.len()
    )
    .into_bytes();
    encoded.extend_from_slice(&payload);
    if made_by(certificate.public_key(), &signed, &encoded) {
        Ok((payload, signature.sig.clone()))
    } else {
        Err("its envelope's signature is not its certificate's".to_owned())
    }
}

/// Whether `signature` over `over` was made by `key`: ECDSA on P-256 with SHA-256 or on
/// P-384 with SHA-384, or Ed25519.
fn made_by(key: &SubjectPublicKeyInfo<'_>, signature: &[u8], over: &[u8]) -> bool {
    let curve = key
        .algorithm
        .parameters
        .as_ref()
        .and_then(|parameters| parameters.as_oid().ok());
    let algorithms: [(Option<Oid<'_>>, Oid<'_>, &'static dyn VerificationAlgorithm); 3] = [
        (
            Some(OID_EC_P256),
            x509_parser::oid_registry::OID_KEY_TYPE_EC_PUBLIC_KEY,
            &ECDSA_P256_SHA256_ASN1,
        ),
        (
            Some(OID_NIST_EC_P384),
            x509_parser::oid_registry::OID_KEY_TYPE_EC_PUBLIC_KEY,
            &ECDSA_P384_SHA384_ASN1,
        ),
        (None, OID_SIG_ED25519, &ED25519),
    ];
    algorithms
        .into_iter()
        .find(|(on, kind, _)| *kind == key.algorithm.algorithm && *on == curve)
        .is_some_and(|(_, _, algorithm)| {
            UnparsedPublicKey::new(algorithm, key.subject_public_key.data.as_ref())
                .verify(over, signature)
                .is_ok()
        })
}

/// Whether `payload` is an in-toto statement about the image at `digest`.
fn about(payload: &[u8], digest: &str) -> Result<(), String> {
    let hex = digest
        .strip_prefix("sha256:")
        .ok_or_else(|| format!("{digest} is not a SHA-256 digest"))?;
    let statement: serde_json::Value = serde_json::from_slice(payload)
        .map_err(|why| format!("its statement is not readable ({why})"))?;
    let kind = statement
        .get("_type")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    if !STATEMENTS.contains(&kind) {
        return Err("its payload is not an in-toto statement".to_owned());
    }
    let names = statement
        .get("subject")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|subjects| {
            subjects.iter().any(|one| {
                one.get("digest")
                    .and_then(|named| named.get("sha256"))
                    .and_then(serde_json::Value::as_str)
                    == Some(hex)
            })
        });
    if names {
        Ok(())
    } else {
        Err(format!("its statement is not about {digest}"))
    }
}

/// Standard base64, decoded.
fn decoded(text: &str) -> Option<Vec<u8>> {
    base64::engine::general_purpose::STANDARD.decode(text).ok()
}

/// Bytes as lower-case hex.
fn hexed(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

#[cfg(test)]
mod tests;
