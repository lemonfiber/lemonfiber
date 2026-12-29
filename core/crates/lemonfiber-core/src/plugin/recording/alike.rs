//! Whether a recording holds what was taken again, where a service makes some values
//! afresh on every run: an identifier or a moment is held to its shape alone, also inside a
//! string that holds JSON.

use serde_json::Value;

/// A shape a value a service makes afresh on every run takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// A UUID, in its hyphenated form.
    Uuid,
    /// 32 hexadecimal digits.
    Hex,
    /// An RFC 3339 date and time.
    Moment,
}

/// Whether `held` holds what `taken` does, each string in a shape a service makes afresh
/// on every run differing only where its shape does.
pub(super) fn alike(held: &Value, taken: &Value) -> bool {
    apart(held, taken).is_none()
}

/// The first place, as a JSON pointer, where `held` does not hold what `taken` does by the
/// measure [`alike`] takes; nothing where it does.
pub(super) fn apart(held: &Value, taken: &Value) -> Option<String> {
    apart_at(held, taken, "")
}

/// [`apart`], beneath the place `at`.
fn apart_at(held: &Value, taken: &Value, at: &str) -> Option<String> {
    match (held, taken) {
        (Value::String(one), Value::String(other)) => (one != other
            && shaped(one).is_none_or(|shape| shaped(other) != Some(shape))
            && !encoded(one, other))
        .then(|| at.to_owned()),
        (Value::Array(held), Value::Array(taken)) => held
            .iter()
            .zip(taken)
            .enumerate()
            .find_map(|(index, (one, other))| apart_at(one, other, &format!("{at}/{index}")))
            .or_else(|| (held.len() != taken.len()).then(|| at.to_owned())),
        (Value::Object(held), Value::Object(taken)) => held
            .iter()
            .find_map(|(key, one)| {
                let below = format!("{at}/{}", escaped(key));
                taken
                    .get(key)
                    .map_or(Some(below.clone()), |other| apart_at(one, other, &below))
            })
            .or_else(|| {
                taken
                    .keys()
                    .find(|key| !held.contains_key(*key))
                    .map(|key| format!("{at}/{}", escaped(key)))
            }),
        _ => (held != taken).then(|| at.to_owned()),
    }
}

/// `key` as one step of a JSON pointer.
fn escaped(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// Whether `held` and `taken` each hold a JSON list or object as text, and are alike.
fn encoded(held: &str, taken: &str) -> bool {
    match (
        serde_json::from_str::<Value>(held),
        serde_json::from_str::<Value>(taken),
    ) {
        (Ok(held @ (Value::Array(_) | Value::Object(_))), Ok(taken)) => alike(&held, &taken),
        _ => false,
    }
}

/// The shape `text` takes, where it is one a service makes afresh on every run.
fn shaped(text: &str) -> Option<Shape> {
    if uuid(text) {
        Some(Shape::Uuid)
    } else if text.len() == 32 && text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Some(Shape::Hex)
    } else if text.contains('T') && text.parse::<jiff::Timestamp>().is_ok() {
        Some(Shape::Moment)
    } else {
        None
    }
}

/// Whether `text` is a UUID in its hyphenated form.
fn uuid(text: &str) -> bool {
    let groups: Vec<&str> = text.split('-').collect();
    groups.len() == 5
        && groups.iter().zip([8, 4, 4, 4, 12]).all(|(group, len)| {
            group.len() == len && group.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}

#[cfg(test)]
mod tests;
