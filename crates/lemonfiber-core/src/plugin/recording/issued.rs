//! The places an operation's contract names its answer holding a credential the upstream
//! issues, as it publishes them under `x-lemonfiber-secret`: what a recording writes at
//! each, and where a recording holds such a credential written out.

use serde_json::Value;

use super::scrubbed::REDACTED;

/// What stands in a place for each of a list.
const EACH: &str = "/*";

/// The string at each of `places` in `answer`, where it holds one.
pub(super) fn issued(places: &[&str], answer: &Value) -> Vec<String> {
    places
        .iter()
        .flat_map(|place| held_at(answer, place))
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// `answer` with [`REDACTED`] at each of `places` where it holds a string that is not
/// empty, and every other value it holds as it is.
pub(super) fn redacted(places: &[&str], mut answer: Value) -> Value {
    for place in places {
        redact(&mut answer, place);
    }
    answer
}

/// The first of `places` at which `answer` holds a string that is not empty and is not
/// [`REDACTED`]: a credential written out where a recording writes [`REDACTED`].
pub(super) fn written_out<'p>(places: &[&'p str], answer: &Value) -> Option<&'p str> {
    places.iter().copied().find(|place| {
        held_at(answer, place)
            .into_iter()
            .any(|at| credential(at) && at.as_str() != Some(REDACTED))
    })
}

/// Each value of `answer` at `place`, a JSON pointer in which `*` is each of a list.
fn held_at<'v>(answer: &'v Value, place: &str) -> Vec<&'v Value> {
    match place.split_once(EACH) {
        None => answer.pointer(place).into_iter().collect(),
        Some((list, within)) => answer
            .pointer(list)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .flat_map(|one| held_at(one, within))
            .collect(),
    }
}

/// [`REDACTED`] written at `place` of `answer` as [`held_at`] reads it.
fn redact(answer: &mut Value, place: &str) {
    match place.split_once(EACH) {
        None => {
            if let Some(at) = answer.pointer_mut(place).filter(|at| credential(at)) {
                *at = Value::String(REDACTED.to_owned());
            }
        }
        Some((list, within)) => answer
            .pointer_mut(list)
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
            .for_each(|one| redact(one, within)),
    }
}

/// Whether `value` is a string that is not empty.
fn credential(value: &Value) -> bool {
    value.as_str().is_some_and(|text| !text.is_empty())
}

#[cfg(test)]
mod tests;
