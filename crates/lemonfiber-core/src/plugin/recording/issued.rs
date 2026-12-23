//! The places an operation's contract names its answer holding a credential the upstream
//! issues, as it publishes them under `x-lemonfiber-secret`: what a recording writes at
//! each, and where a recording holds such a credential written out.

use serde_json::Value;

use super::scrubbed::REDACTED;

/// The string at each of `places` in `answer`, where it holds one.
pub(super) fn issued(places: &[&str], answer: &Value) -> Vec<String> {
    places
        .iter()
        .filter_map(|place| answer.pointer(place).and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

/// `answer` with [`REDACTED`] at each of `places` where it holds a string that is not
/// empty, and every other value it holds as it is.
pub(super) fn redacted(places: &[&str], mut answer: Value) -> Value {
    for place in places {
        if let Some(at) = answer.pointer_mut(place).filter(|at| credential(at)) {
            *at = Value::String(REDACTED.to_owned());
        }
    }
    answer
}

/// The first of `places` at which `answer` holds a string that is not empty and is not
/// [`REDACTED`]: a credential written out where a recording writes [`REDACTED`].
pub(super) fn written_out<'p>(places: &[&'p str], answer: &Value) -> Option<&'p str> {
    places.iter().copied().find(|place| {
        answer
            .pointer(place)
            .is_some_and(|at| credential(at) && at.as_str() != Some(REDACTED))
    })
}

/// Whether `value` is a string that is not empty.
fn credential(value: &Value) -> bool {
    value.as_str().is_some_and(|text| !text.is_empty())
}

#[cfg(test)]
mod tests;
