//! A cosign keyless signature: one made under a Fulcio certificate it carries beside it,
//! with the transparency log's promise of a `hashedrekord` entry for it.

use lemonfiber_ports::registry::Offered;
use serde::Deserialize;
use x509_parser::prelude::{FromDer, X509Certificate};

use super::logged::{promised, unarmoured};
use super::{chained, decoded, hexed, made_by, named, Root};

/// The kind and version of the log entry a cosign signature is entered as.
const HASHED: (&str, &str) = ("hashedrekord", "0.0.1");

/// The log's promise of an entry, as a cosign signature carries it.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Promise {
    signed_entry_timestamp: String,
    payload: Entry,
}

/// The entry the log promised.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    body: String,
    integrated_time: i64,
    log_index: u64,
    #[serde(rename = "logID")]
    log_id: String,
}

/// Whether `offered` is a keyless signature of the image at `digest` by the identity
/// `issuer` and `subject` name, under `root`.
pub(super) fn certified(
    root: &Root,
    offered: &Offered,
    digest: &str,
    (issuer, subject): (&str, &str),
) -> Result<(), String> {
    let certified = offered
        .certified
        .as_ref()
        .ok_or("it carries no certificate")?;
    let leaf = unarmoured(&certified.certificate).ok_or("its certificate is not PEM")?;
    let (_, certificate) = X509Certificate::from_der(&leaf)
        .map_err(|why| format!("its certificate is not readable ({why})"))?;
    let promise: Promise = serde_json::from_str(
        certified
            .logged
            .as_deref()
            .ok_or("it carries no entry of the transparency log")?,
    )
    .map_err(|why| format!("its log entry is not readable ({why})"))?;
    let at = promise.payload.integrated_time;

    chained(root, &certificate, at)?;
    named(&certificate, issuer, subject)?;
    if !made_by(
        certificate.public_key(),
        &offered.signature,
        offered.payload.as_bytes(),
    ) {
        return Err("its signature is not its certificate's".to_owned());
    }
    super::super::about(&offered.payload, digest)?;
    let key_id = unhexed(&promise.payload.log_id).ok_or("its log names no key")?;
    promised(
        root,
        (&key_id, promise.payload.log_index, at),
        &promise.payload.body,
        &promise.signed_entry_timestamp,
    )?;
    hashed(&promise.payload.body, offered, &leaf)
}

/// Whether the entry the log signed is this signature's: its payload's digest, its
/// signature and the certificate that made it.
pub(super) fn hashed(body: &str, offered: &Offered, leaf: &[u8]) -> Result<(), String> {
    let body: serde_json::Value = decoded(body)
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .ok_or("its log entry's body is not readable")?;
    let text = |path: &[&str]| {
        path.iter()
            .try_fold(&body, |at, key| at.get(key))
            .and_then(serde_json::Value::as_str)
    };
    let (kind, version) = (
        text(&["kind"]).unwrap_or_default(),
        text(&["apiVersion"]).unwrap_or_default(),
    );
    if (kind, version) != HASHED {
        return Err(format!(
            "its log entry is of kind {kind} {version} rather than {} {}",
            HASHED.0, HASHED.1
        ));
    }
    let digest =
        hexed(ring::digest::digest(&ring::digest::SHA256, offered.payload.as_bytes()).as_ref());
    if text(&["spec", "data", "hash", "algorithm"]) != Some("sha256")
        || text(&["spec", "data", "hash", "value"]) != Some(digest.as_str())
    {
        return Err("its log entry is for another payload".to_owned());
    }
    let signed = text(&["spec", "signature", "content"])
        .and_then(decoded)
        .is_some_and(|signature| signature == offered.signature);
    let by = text(&["spec", "signature", "publicKey", "content"])
        .and_then(super::logged::armoured)
        .is_some_and(|der| der == leaf);
    if signed && by {
        Ok(())
    } else {
        Err("its log entry is for another signature or certificate".to_owned())
    }
}

/// Lower-case or upper-case hex, decoded.
pub(super) fn unhexed(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| {
            text.get(at..at + 2)
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
        })
        .collect()
}
