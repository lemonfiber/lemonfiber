//! What a request holds that its adapter's declared minor does not reach.
//!
//! A field an operation gained after its major was published carries the minor it was added
//! at, on the schema the published document shows. An adapter declaring a lower minor
//! refuses a request holding it whole, so what is asked is held to that schema before it
//! is sent.

use lemonfiber_ports::service::SINCE;
use serde_json::Value;

use crate::conformance::{field, resolved};
use crate::schema::{ANY_OF, ITEMS, OTHERS, TEXT, TYPE};

/// One field a request holds that was added after the minor its adapter declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ahead {
    /// Where it is in the request, its names joined by `.`.
    pub(crate) field: String,
    /// The minor it was added at, or took this form at.
    pub(crate) since: u64,
}

/// The first field of `asked`, which `root` describes, that was added after `minor`, or
/// holds text where `root` took it as text only after `minor`; none where every one was
/// there by `minor`.
pub(crate) fn ahead(asked: &Value, root: &Value, minor: u32) -> Option<Ahead> {
    beneath(asked, root, root, minor, "")
}

/// As [`ahead`], for `asked` at `at`, which `schema` of `root` describes.
fn beneath(asked: &Value, schema: &Value, root: &Value, minor: u32, at: &str) -> Option<Ahead> {
    match asked {
        Value::Object(fields) => fields.iter().find_map(|(name, value)| {
            let described =
                field(schema, root, name, 0).or_else(|| resolved(schema, root, 0).get(OTHERS))?;
            let at = if at.is_empty() {
                name.clone()
            } else {
                format!("{at}.{name}")
            };
            after(described, minor)
                .map(|since| Ahead {
                    field: at.clone(),
                    since,
                })
                .or_else(|| beneath(value, described, root, minor, &at))
        }),
        Value::Array(items) => {
            let described = resolved(schema, root, 0).get(ITEMS)?;
            items
                .iter()
                .find_map(|item| beneath(item, described, root, minor, at))
        }
        Value::String(_) => resolved(schema, root, 0)
            .get(ANY_OF)?
            .as_array()?
            .iter()
            .filter(|form| form.get(TYPE).and_then(Value::as_str) == Some(TEXT))
            .find_map(|form| after(form, minor))
            .map(|since| Ahead {
                field: at.to_owned(),
                since,
            }),
        _ => None,
    }
}

/// The minor `described` says it was added at, where that is after `minor`.
fn after(described: &Value, minor: u32) -> Option<u64> {
    described
        .get(SINCE)
        .and_then(Value::as_u64)
        .filter(|since| *since > u64::from(minor))
}

#[cfg(test)]
mod tests;
