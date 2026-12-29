//! Whether Rekor signed an entry for a signature, under a key the trusted root names.

use x509_parser::prelude::FromDer;
use x509_parser::x509::SubjectPublicKeyInfo;

use super::{decoded, hexed, made_by, LogEntry, Root, ENTRY};

/// Whether the log signed an entry for this envelope, signed by this certificate, under a
/// key the root trusted at `at`.
pub(super) fn logged(
    root: &Root,
    entry: &LogEntry,
    at: i64,
    (payload, signature, leaf): (&[u8], &str, &[u8]),
) -> Result<(), String> {
    if (
        entry.kind_version.kind.as_str(),
        entry.kind_version.version.as_str(),
    ) != ENTRY
    {
        return Err(format!(
            "its log entry is of kind {} {} rather than {} {}",
            entry.kind_version.kind, entry.kind_version.version, ENTRY.0, ENTRY.1
        ));
    }
    let promise = entry
        .inclusion_promise
        .as_ref()
        .ok_or("its log entry carries no signed entry timestamp")?;
    let key_id = decoded(&entry.log_id.key_id).ok_or("its log names no key")?;
    let index: u64 = entry
        .log_index
        .parse()
        .map_err(|_| "its log entry names no index".to_owned())?;
    promised(
        root,
        (&key_id, index, at),
        &entry.canonicalized_body,
        &promise.signed_entry_timestamp,
    )?;
    bound(&entry.canonicalized_body, payload, signature, leaf)
}

/// Whether a log the root trusted at `at`, its key's digest `key_id`, signed the entry
/// `body` it took at `index` then, by the signed entry timestamp `stamp`.
pub(super) fn promised(
    root: &Root,
    (key_id, index, at): (&[u8], u64, i64),
    body: &str,
    stamp: &str,
) -> Result<(), String> {
    let log = root
        .tlogs
        .iter()
        .find(|one| {
            decoded(&one.log_id.key_id).is_some_and(|named| named == key_id)
                && one.public_key.valid_for.holds(at)
        })
        .ok_or("its log entry is in no log the trusted root trusted at the time")?;
    let canonical = format!(
        r#"{{"body":"{body}","integratedTime":{at},"logID":"{}","logIndex":{index}}}"#,
        hexed(key_id)
    );
    let key = decoded(&log.public_key.raw_bytes).ok_or("the log's key is not base64")?;
    let (_, key) = SubjectPublicKeyInfo::from_der(&key)
        .map_err(|why| format!("the log's key is not readable ({why})"))?;
    let stamped = decoded(stamp).ok_or("its signed entry timestamp is not base64")?;
    if made_by(&key, &stamped, canonical.as_bytes()) {
        Ok(())
    } else {
        Err("the log did not sign the entry it carries".to_owned())
    }
}

/// Whether the entry the log signed is this envelope's: its payload's digest, its
/// signature and the certificate that made it.
pub(super) fn bound(
    body: &str,
    payload: &[u8],
    signature: &str,
    leaf: &[u8],
) -> Result<(), String> {
    let body: serde_json::Value = decoded(body)
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .ok_or("its log entry's body is not readable")?;
    let spec = body.get("spec");
    let hashed = spec
        .and_then(|spec| spec.get("payloadHash"))
        .and_then(|hash| hash.get("value"))
        .and_then(serde_json::Value::as_str);
    let digest = hexed(ring::digest::digest(&ring::digest::SHA256, payload).as_ref());
    if hashed != Some(digest.as_str()) {
        return Err("its log entry is for another payload".to_owned());
    }
    let signed = spec
        .and_then(|spec| spec.get("signatures"))
        .and_then(serde_json::Value::as_array)
        .is_some_and(|signatures| {
            signatures.iter().any(|one| {
                one.get("signature").and_then(serde_json::Value::as_str) == Some(signature)
                    && one
                        .get("verifier")
                        .and_then(serde_json::Value::as_str)
                        .and_then(armoured)
                        .is_some_and(|der| der == leaf)
            })
        });
    if signed {
        Ok(())
    } else {
        Err("its log entry is for another signature or certificate".to_owned())
    }
}

/// The DER a base64 PEM certificate carries.
pub(super) fn armoured(verifier: &str) -> Option<Vec<u8>> {
    unarmoured(&String::from_utf8(decoded(verifier)?).ok()?)
}

/// The DER a PEM certificate carries.
pub(super) fn unarmoured(pem: &str) -> Option<Vec<u8>> {
    let body: String = pem
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect();
    decoded(&body)
}
