//! The words of an answer: whatever text a service may have written into one, handed to
//! [`Withholding`] before anything reads it.
//!
//! Every text of an answer is such words but the ones named here, so a field nobody has named is
//! handed over from its first day. What is named has to arrive as it was said: lemonfiber compares
//! it, sends it back or serves it, or it is a secret the operation is asked for.

use serde_json::Value;

use crate::carrying::{HARMLESS, PLAIN};

/// Who takes out of the words an adapter answered what they may not repeat.
pub trait Withholding: Send + Sync {
    /// Take out of each of `words` what it may not repeat, and say whether that changed any.
    fn withhold(&self, words: Vec<&mut String>) -> bool;

    /// Each of `values` crosses between lemonfiber and an adapter now: no word answered from now on
    /// may repeat it.
    fn handed(&self, values: Vec<Handed<'_>>);
}

/// A value that crossed between lemonfiber and an adapter. Its `Debug` leaves the value out.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Handed<'v> {
    /// A secret.
    Secret(&'v str),
    /// What may be one: nobody has said what its field holds, or it is an address.
    Doubted(&'v str),
}

impl std::fmt::Debug for Handed<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Secret(_) => "Secret",
            Self::Doubted(_) => "Doubted",
        })
    }
}

/// Nothing withheld, for the reason given.
pub struct Unwithheld(pub &'static str);

impl Withholding for Unwithheld {
    fn withhold(&self, _words: Vec<&mut String>) -> bool {
        false
    }

    fn handed(&self, _values: Vec<Handed<'_>>) {}
}

/// Each name of a field beside [`HARMLESS`] whose text is no words of a service's: an address, an
/// id, a hash, one of a few fixed values, what is put back as it was read, or a secret the
/// operation is asked for.
const DATA: &[&str] = &[
    "accounts",
    "adapter",
    "address",
    "api_key",
    "application",
    "applied",
    "approve_at",
    "backdrop",
    "base",
    "base_url",
    "besides",
    "by",
    "came_to",
    "carried",
    "catalogue",
    "certification",
    "check",
    "code",
    "codes",
    "completed",
    "cover",
    "credential",
    "daily",
    "direct",
    "domain",
    "download_id",
    "exempt",
    "expires_on",
    "field",
    "filter",
    "formats",
    "from",
    "header",
    "headers",
    "hearing",
    "held",
    "hosts",
    "hours",
    "icon",
    "kept_out",
    "key",
    "kind",
    "known_at",
    "link",
    "locks",
    "media_status",
    "medium",
    "mode",
    "native",
    "next",
    "occasions",
    "on",
    "on_disk",
    "outcome",
    "page",
    "parameter",
    "parameters",
    "pass",
    "pattern",
    "pins",
    "playlist",
    "poster",
    "presented",
    "preset",
    "profile",
    "protocol",
    "proxy",
    "query",
    "queued",
    "refused",
    "release",
    "request_status",
    "rest",
    "schemes",
    "session",
    "shape",
    "sound",
    "source",
    "space",
    "stage",
    "standing",
    "state",
    "status",
    "stream",
    "tags",
    "taken_out",
    "target",
    "tls",
    "to",
    "token",
    "tokens",
    "told",
    "transcoded",
    "units",
    "unrated",
    "upstream",
    "url",
    "user",
    "user_agent",
    "username",
    "uuid",
    "value",
    "watches",
    "which",
    "widgets",
];

/// Each field that holds one of a few fixed values in one operation and words in others.
const FIXED: &[(&str, &str, &str)] = &[("invite.decline", "lapses", "why")];

/// Each field that is a secret wherever an operation is asked with it.
const SECRET: &[&str] = &[
    "api-key",
    "api_key",
    "key",
    "password",
    "replacement",
    "sealed",
    "secret",
    "token",
];

/// Each field that is a secret in one operation asked with it and holds none elsewhere: the id a
/// sign-in by a code is finished with, and what the gate presents, which is answered as a digest.
const SECRET_IN: &[(&str, &str, &str)] = &[
    ("identity.source", "signed_by_code", "id"),
    ("request.gate", "admit", "credential"),
];

/// Whether `operation` of `capability` is asked with a secret in the field `name`.
fn is_a_secret(capability: &str, operation: &str, name: &str) -> bool {
    SECRET.contains(&name) || SECRET_IN.contains(&(capability, operation, name))
}

/// Each name in [`DATA`] that is a secret in some operation asked with it and not in others.
const DOUBTED: &[&str] = &[
    "application",
    "code",
    "credential",
    "url",
    "user",
    "username",
    "value",
];

/// Each other field an operation is asked with that holds no secret: a place in a list, a time, one
/// of a few fixed values, or words of the operator's or of an earlier answer.
const ASKED: &[&str] = &[
    "after",
    "at",
    "claimed",
    "description",
    "heard",
    "kinds",
    "line",
    "pin",
    "region",
    "unit",
];

/// The field that holds the name a download is filed under, or how a client names it.
const CATEGORY: &str = "category";

/// Whether the text of the field `name` an operation is asked with may be a secret: one nobody has
/// named may.
fn may_be_a_secret(name: &str) -> bool {
    let is_named = [HARMLESS, PLAIN, DATA, ASKED]
        .iter()
        .any(|named| named.contains(&name));
    !is_named || SECRET.contains(&name) || DOUBTED.contains(&name)
}

/// Every text of `asked`, which `operation` of `capability` is asked with, that is or may be a
/// secret, and every address in it, which may hold one.
pub(crate) fn secrets<'v>(capability: &str, operation: &str, asked: &'v Value) -> Vec<Handed<'v>> {
    let mut found = Vec::new();
    let mut left = vec![("", asked)];
    while let Some((field, value)) = left.pop() {
        match value {
            Value::String(text) if is_a_secret(capability, operation, field) => {
                found.push(Handed::Secret(text));
            }
            Value::String(text) if may_be_a_secret(field) || text.contains("://") => {
                found.push(Handed::Doubted(text));
            }
            Value::Array(items) => left.extend(items.iter().map(|item| (field, item))),
            Value::Object(fields) => left.extend(
                fields
                    .iter()
                    .filter(|(name, _)| *name != CATEGORY)
                    .map(|(name, value)| (name.as_str(), value)),
            ),
            _ => {}
        }
    }
    found
}

/// What stands in a place for each of a list.
pub const EACH: &str = "/*";

/// Each value of `answer` at `place`, a JSON pointer in which `*` is each of a list.
#[must_use]
pub fn held_at<'v>(answer: &'v Value, place: &str) -> Vec<&'v Value> {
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

/// The secret at each of `places` in `answer`, where it holds one.
pub(crate) fn issued<'v>(places: &[&str], answer: &'v Value) -> Vec<Handed<'v>> {
    places
        .iter()
        .flat_map(|place| held_at(answer, place))
        .filter_map(Value::as_str)
        .map(Handed::Secret)
        .collect()
}

/// Whether the text of the field `name`, answered by `operation` of `capability`, is words.
fn is_words(capability: &str, operation: &str, name: &str) -> bool {
    !HARMLESS.contains(&name)
        && !DATA.contains(&name)
        && !FIXED.contains(&(capability, operation, name))
}

/// Every text among the words of `answer`, which `operation` of `capability` answered. An answer
/// that is a text itself, or a list of them, names no field and holds none.
pub(crate) fn words<'v>(
    capability: &str,
    operation: &str,
    answer: &'v mut Value,
) -> Vec<&'v mut String> {
    let mut found = Vec::new();
    let mut left = vec![(false, answer)];
    while let Some((is_said, value)) = left.pop() {
        match value {
            Value::String(text) if is_said => found.push(text),
            Value::Array(items) => left.extend(items.iter_mut().map(|item| (is_said, item))),
            Value::Object(fields) => left.extend(
                fields
                    .iter_mut()
                    .map(|(name, value)| (is_words(capability, operation, name), value)),
            ),
            _ => {}
        }
    }
    found
}

#[cfg(test)]
mod tests;
