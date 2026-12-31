use std::collections::BTreeSet;

use serde_json::Value;

use super::{carries_a_secret, CARRYING};

/// Each name of a field that takes text and holds no secret, whatever operation is asked with it.
const ORDINARY: &[&str] = &[
    "after",
    "app",
    "carried",
    "category",
    "certificate",
    "channel",
    "closes_by",
    "codes",
    "device",
    "direct",
    "file",
    "files",
    "folder",
    "held_as",
    "host",
    "id",
    "language",
    "libraries",
    "media_server_id",
    "media_type",
    "member",
    "members",
    "month",
    "name",
    "names",
    "notices",
    "now",
    "origin",
    "origins",
    "path",
    "pin",
    "protocol",
    "provider",
    "proxy",
    "reference",
    "region",
    "root_folder",
    "tag",
    "term",
    "title",
];

/// Each field that holds no secret in one operation and might by its name, by the capability,
/// the operation, the field and what it holds there.
const PLAIN: &[(&str, &str, &str, &str)] = &[
    (
        "indexer.search",
        "add_proxy",
        "url",
        "a service on the stack's own network",
    ),
    (
        "indexer.search",
        "test_application",
        "base_url",
        "a service on the stack's own network",
    ),
    (
        "media.serve",
        "trust_only",
        "address",
        "the address of a proxy, without a scheme",
    ),
    (
        "proxy.front",
        "apply",
        "key",
        "the file a certificate's key is in",
    ),
];

/// The mark of a field that holds a secret.
const MARK: &str = "x-lemonfiber-secret";

fn is_plain(capability: &str, operation: &str, field: &str) -> bool {
    ORDINARY.contains(&field)
        || PLAIN
            .iter()
            .any(|(of, asked, named, _)| (*of, *asked, *named) == (capability, operation, field))
}

/// Whether what `schema`, a part of `root`, describes may hold text of its own.
fn takes_text(schema: &Value, root: &Value, within: &mut Vec<String>) -> bool {
    let Value::Object(held) = schema else {
        return true;
    };
    if let Some(at) = held.get("$ref").and_then(Value::as_str) {
        if within.iter().any(|one| one == at) {
            return false;
        }
        within.push(at.to_owned());
        return root
            .pointer(at.trim_start_matches('#'))
            .is_none_or(|named| takes_text(named, root, within));
    }
    if held.contains_key("enum") || held.contains_key("const") {
        return false;
    }
    let one_of: Vec<&Value> = ["anyOf", "oneOf", "allOf"]
        .iter()
        .filter_map(|each| held.get(*each).and_then(Value::as_array))
        .flatten()
        .collect();
    if !one_of.is_empty() {
        return one_of.into_iter().any(|one| takes_text(one, root, within));
    }
    let kinds: Vec<&str> = match held.get("type") {
        Some(Value::String(kind)) => vec![kind],
        Some(Value::Array(kinds)) => kinds.iter().filter_map(Value::as_str).collect(),
        _ => return true,
    };
    kinds.contains(&"string")
        || (kinds.contains(&"array")
            && held
                .get("items")
                .is_none_or(|items| takes_text(items, root, within)))
        || (kinds.contains(&"object")
            && held.get("additionalProperties") != Some(&Value::Bool(false)))
}

/// Each field of `schema`, a part of `root`, that may hold text, and whether anything in it is
/// marked as a secret.
fn fields(schema: &Value, root: &Value, found: &mut BTreeSet<String>) -> bool {
    match schema {
        Value::Object(held) => {
            if let Some(Value::Object(properties)) = held.get("properties") {
                found.extend(
                    properties
                        .iter()
                        .filter(|(_, one)| takes_text(one, root, &mut Vec::new()))
                        .map(|(name, _)| name.clone()),
                );
            }
            held.values().fold(held.contains_key(MARK), |marked, one| {
                fields(one, root, found) || marked
            })
        }
        Value::Array(held) => held
            .iter()
            .fold(false, |marked, one| fields(one, root, found) || marked),
        _ => false,
    }
}

#[test]
fn every_operation_a_secret_can_cross_in_is_named() {
    for capability in crate::capabilities::all() {
        for operation in &capability.operations {
            if carries_a_secret(capability.name, operation.name) {
                continue;
            }
            let asked = operation.asked.as_value();
            let mut found = BTreeSet::new();
            let is_marked = fields(asked, asked, &mut found);
            assert!(
                !is_marked && operation.secret.is_empty(),
                "{} {} is marked as holding a secret",
                capability.name,
                operation.name
            );
            let unjudged: Vec<&String> = found
                .iter()
                .filter(|field| !is_plain(capability.name, operation.name, field))
                .collect();
            assert!(
                unjudged.is_empty(),
                "{} {} is asked with {unjudged:?}: name the operation in CARRYING where one may \
                 hold a secret, and the field in ORDINARY or PLAIN where none does",
                capability.name,
                operation.name
            );
        }
    }
}

#[test]
fn a_field_that_may_hold_anything_or_is_marked_is_found() {
    let schema = serde_json::json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "any": true,
            "bare": {"description": "Whatever it was."},
            "count": {"type": "integer"},
            "held": {"$ref": "#/$defs/Held"},
            "map": {"type": "object", "additionalProperties": {"type": "string"}},
            "sort": {"type": "string", "enum": ["one"]},
            "text": {"type": ["string", "null"]},
            "texts": {"type": "array", "items": {"type": "string"}},
        },
        "$defs": {"Held": {
            "type": "object",
            "additionalProperties": false,
            "properties": {"rest": {"type": "string"}, "held": {"$ref": "#/$defs/Held"}},
        }},
    });
    let mut found = BTreeSet::new();
    assert!(!fields(&schema, &schema, &mut found));
    let named: Vec<&str> = found.iter().map(String::as_str).collect();
    assert_eq!(named, ["any", "bare", "map", "rest", "text", "texts"]);
    let marked = serde_json::json!({"properties": {"count": {"type": "integer", MARK: true}}});
    assert!(fields(&marked, &marked, &mut BTreeSet::new()));
}

#[test]
fn each_one_is_an_operation_a_contract_declares_and_is_named_once() {
    let declared: BTreeSet<(&str, &str)> = crate::capabilities::all()
        .into_iter()
        .flat_map(|capability| {
            let name = capability.name;
            capability
                .operations
                .into_iter()
                .map(move |operation| (name, operation.name))
        })
        .collect();
    let named: BTreeSet<(&str, &str)> = CARRYING.iter().copied().collect();
    assert_eq!(named.len(), CARRYING.len());
    assert_eq!(named.difference(&declared).next(), None);
    let plain: BTreeSet<(&str, &str)> = PLAIN.iter().map(|(of, asked, ..)| (*of, *asked)).collect();
    assert_eq!(plain.difference(&declared).next(), None);
    assert_eq!(plain.intersection(&named).next(), None);
}
