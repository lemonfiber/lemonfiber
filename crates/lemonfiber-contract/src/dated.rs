//! What a field's schema says of the minors of its contract: the one it was added at, and the
//! one it may be left out from.
//!
//! A field added at a minor is asked of no speaker of a lower one. A field that may be left out
//! from a minor is one every speaker of a lower one is told.

use lemonfiber_ports::service::{OPTIONAL_SINCE, SINCE};
use serde_json::Value;

/// The minor `described` says it was added at, where that is after `minor`.
pub(crate) fn added_after(described: &Value, minor: u32) -> Option<u64> {
    said(described, SINCE).filter(|since| *since > u64::from(minor))
}

/// The minor `described` says it may be left out from, where that is after `minor`: a speaker
/// of `minor` is told it.
pub(crate) fn needed_until(described: &Value, minor: u32) -> Option<u64> {
    said(described, OPTIONAL_SINCE).filter(|since| *since > u64::from(minor))
}

/// Whether `described` says that a speaker of `minor` may be asked without it.
pub(crate) fn may_be_left_out(described: &Value, minor: u32) -> bool {
    said(described, OPTIONAL_SINCE).is_some_and(|since| since <= u64::from(minor))
}

/// The minor `described` carries under `mark`.
fn said(described: &Value, mark: &str) -> Option<u64> {
    described.get(mark).and_then(Value::as_u64)
}

/// Every mark in `value` that names a minor per contract, put down to `capability`'s own.
pub(crate) fn mark(capability: &str, value: &mut Value) {
    match value {
        Value::Object(entries) => {
            for (key, held) in entries.iter_mut() {
                let own = (key == SINCE)
                    .then(|| held.get(capability).cloned())
                    .flatten();
                match own {
                    Some(own) => *held = own,
                    None => mark(capability, held),
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                mark(capability, item);
            }
        }
        _ => {}
    }
}

/// The minor each field `schema` describes, at any depth, says it was added at or may be left
/// out from.
pub(crate) fn minors(schema: &Value) -> Vec<u32> {
    match schema {
        Value::Object(entries) => entries
            .iter()
            .flat_map(|(key, value)| {
                let own = [SINCE, OPTIONAL_SINCE]
                    .contains(&key.as_str())
                    .then(|| value.as_u64().and_then(|minor| u32::try_from(minor).ok()))
                    .flatten();
                own.into_iter().chain(minors(value))
            })
            .collect(),
        Value::Array(items) => items.iter().flat_map(minors).collect(),
        _ => Vec::new(),
    }
}
