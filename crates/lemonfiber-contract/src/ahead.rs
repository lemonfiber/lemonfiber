//! What keeps a request from an adapter by the minor it declares.
//!
//! A field an operation gained after its major was published carries the minor it was added
//! at, on the schema the published document shows. An adapter declaring a lower minor
//! refuses a request holding it whole. A field that may be left out from a minor is one an
//! adapter declaring a lower minor has to be told. So what is asked is held to that schema
//! before it is sent.

use serde_json::{Map, Value};

use crate::conformance::{field, resolved, COMBINED};
use crate::dated::{added_after, needed_until};
use crate::schema::{ITEMS, OTHERS, PROPERTIES, TEXT, TYPE};

/// One field that keeps a request from an adapter by the minor it declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ahead {
    /// The request holds it, and the adapter was built before it.
    Added(Field),
    /// The request leaves it out, and the adapter has to be told it.
    Missing(Field),
}

/// A field and the minor that keeps a request from an adapter declaring a lower one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Field {
    /// Where it is in the request, its names joined by `.`.
    pub(crate) named: String,
    /// The minor it was added at, took this form at or may be left out from.
    pub(crate) since: u64,
}

/// The first field of `asked`, which `root` describes, that was added after `minor` or holds
/// text where `root` took it as text only after `minor`, or that `asked` leaves out where
/// that is allowed only after `minor`; none where an adapter declaring `minor` reads it all.
pub(crate) fn ahead(asked: &Value, root: &Value, minor: u32) -> Option<Ahead> {
    beneath(asked, root, root, minor, "")
}

/// As [`ahead`], for `asked` at `at`, which `schema` of `root` describes.
fn beneath(asked: &Value, schema: &Value, root: &Value, minor: u32, at: &str) -> Option<Ahead> {
    match asked {
        Value::Object(fields) => fields
            .iter()
            .find_map(|(name, value)| {
                let described = field(schema, root, name, 0)
                    .or_else(|| resolved(schema, root, 0).get(OTHERS))?;
                let named = within(at, name);
                match added_after(described, minor) {
                    Some(since) => Some(Ahead::Added(Field { named, since })),
                    None => beneath(value, described, root, minor, &named),
                }
            })
            .or_else(|| missing(fields, schema, root, minor, at)),
        Value::Array(items) => {
            let described = resolved(schema, root, 0).get(ITEMS)?;
            items
                .iter()
                .find_map(|item| beneath(item, described, root, minor, at))
        }
        Value::String(_) => text_after(schema, root, minor).map(|since| {
            Ahead::Added(Field {
                named: at.to_owned(),
                since,
            })
        }),
        _ => None,
    }
}

/// The first field `fields`, at `at`, leaves out that a speaker of `minor` has to be told, by
/// what `schema` of `root` says of it.
fn missing(
    fields: &Map<String, Value>,
    schema: &Value,
    root: &Value,
    minor: u32,
    at: &str,
) -> Option<Ahead> {
    let described = described(schema, root, 0)?;
    described
        .iter()
        .filter(|(name, _)| !fields.contains_key(*name))
        .find_map(|(name, described)| {
            let since = needed_until(described, minor)?;
            Some(Ahead::Missing(Field {
                named: within(at, name),
                since,
            }))
        })
}

/// The fields of what `schema` of `root` describes: its own, or those of the first schema it
/// combines that has any, having followed `followed` references.
fn described<'s>(
    schema: &'s Value,
    root: &'s Value,
    followed: usize,
) -> Option<&'s Map<String, Value>> {
    let schema = resolved(schema, root, followed);
    let own = schema.get(PROPERTIES).and_then(Value::as_object);
    own.or_else(|| {
        COMBINED
            .iter()
            .filter_map(|combined| schema.get(*combined).and_then(Value::as_array))
            .flatten()
            .find_map(|form| described(form, root, followed + 1))
    })
}

/// The field `name` of what is at `at`.
fn within(at: &str, name: &str) -> String {
    if at.is_empty() {
        name.to_owned()
    } else {
        format!("{at}.{name}")
    }
}

/// The minor `schema` of `root` took text at first, where it takes text and every form of it
/// was added after `minor`.
fn text_after(schema: &Value, root: &Value, minor: u32) -> Option<u64> {
    let mut forms = Vec::new();
    texts(schema, root, minor, 0, &mut forms);
    forms
        .into_iter()
        .collect::<Option<Vec<u64>>>()?
        .into_iter()
        .min()
}

/// Every form of text `schema` of `root` takes, itself or through what it combines, each with
/// the minor it was added at where that is after `minor`, having followed `followed` references.
fn texts(schema: &Value, root: &Value, minor: u32, followed: usize, forms: &mut Vec<Option<u64>>) {
    let schema = resolved(schema, root, followed);
    if schema.get(TYPE).and_then(Value::as_str) == Some(TEXT) {
        forms.push(added_after(schema, minor));
    }
    let combined = COMBINED
        .iter()
        .filter_map(|combined| schema.get(*combined).and_then(Value::as_array));
    for form in combined.flatten() {
        texts(form, root, minor, followed + 1, forms);
    }
}

#[cfg(test)]
mod tests;
