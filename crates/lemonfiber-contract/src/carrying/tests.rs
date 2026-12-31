use std::collections::BTreeSet;

use serde_json::Value;

use super::{carries_a_secret, CLEARED};
use crate::Operation;

/// Each name of a field that takes text and holds no secret, whatever operation it is in.
const HARMLESS: &[&str] = &[
    "account",
    "answer",
    "app",
    "bytes",
    "category",
    "certificate",
    "channel",
    "client",
    "closes_by",
    "codes",
    "destination",
    "device",
    "device_id",
    "eta",
    "file",
    "files",
    "fingerprint",
    "folder",
    "format",
    "genres",
    "held_as",
    "host",
    "id",
    "indexer",
    "item",
    "language",
    "languages",
    "libraries",
    "link_directory",
    "media_server_id",
    "media_type",
    "member",
    "member_id",
    "members",
    "method",
    "month",
    "name",
    "names",
    "network",
    "notices",
    "now",
    "number",
    "opt_out",
    "origin",
    "origins",
    "overview",
    "part",
    "path",
    "pin",
    "provider",
    "query",
    "reference",
    "released",
    "removed_in",
    "root_folder",
    "root_folders",
    "route",
    "series",
    "shelf_id",
    "sources",
    "tag",
    "term",
    "title",
    "title_id",
    "tracker",
    "version",
    "window",
];

/// Each operation whose whole answer is text that holds no secret, by its capability.
const HARMLESS_WHOLE: &[(&str, &str)] = &[
    ("books.curate", "files"),
    ("identity.source", "country"),
    ("invite.decline", "page"),
    ("media.serve", "allowed_origins"),
    ("media.serve", "known_proxies"),
    ("music.curate", "files"),
    ("owner.claim", "claimed_by"),
    ("request.intake", "member_for"),
];

/// Each operation with harmless fields alone that is not cleared, by its capability, and why.
const HOLDING: &[(&str, &str, &str)] = &[
    (
        "owner.claim",
        "claim",
        "the adapter hands its upstream the password it holds",
    ),
    (
        "identity.source",
        "replace_admin_password",
        "the adapter hands its upstream the password it holds",
    ),
];

/// What a field of an answer holding a secret is called.
const NAMED: &[&str] = &[
    "api_key",
    "code",
    "credential",
    "key",
    "pass",
    "password",
    "rekey",
    "rest",
    "secret",
    "token",
    "tokens",
];

/// Each field of an answer called so that holds no secret, by the capability, the operation, the
/// field and what it holds.
const NO_SECRET: &[(&str, &str, &str, &str)] = &[
    ("invite.decline", "claims", "token", "a digest"),
    ("invite.decline", "held", "key", "a digest"),
    ("invite.decline", "lapses", "token", "a digest"),
    ("invite.decline", "refusals", "token", "a digest"),
    ("request.gate", "admitted", "credential", "a digest"),
    ("request.gate", "admitted", "tokens", "a digest of each"),
    ("stream.guard", "guarding", "pass", "an address"),
    ("stream.guard", "tried", "key", "a digest"),
];

/// The mark of a field that holds a secret.
const MARK: &str = "x-lemonfiber-secret";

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

/// What is not harmless in what `operation` is asked with and answers.
fn doubted(operation: &Operation) -> Vec<String> {
    let (asked, answered) = (operation.asked.as_value(), operation.answered.as_value());
    let mut found = BTreeSet::new();
    let is_marked = fields(asked, asked, &mut found) | fields(answered, answered, &mut found);
    let is_whole = answered.get("properties").is_none()
        && takes_text(answered, answered, &mut Vec::new())
        && !HARMLESS_WHOLE.contains(&(operation.capability, operation.name));
    let mut doubted: Vec<String> = found
        .into_iter()
        .filter(|field| !HARMLESS.contains(&field.as_str()))
        .collect();
    doubted.extend(is_whole.then(|| "the whole answer".to_owned()));
    doubted.extend((is_marked || !operation.secret.is_empty()).then(|| "a mark".to_owned()));
    doubted
}

fn operations() -> Vec<Operation> {
    crate::capabilities::all()
        .into_iter()
        .flat_map(|capability| capability.operations)
        .collect()
}

#[test]
fn an_operation_is_cleared_where_every_text_in_it_is_harmless_and_nowhere_else() {
    for operation in operations() {
        let (capability, name) = (operation.capability, operation.name);
        let doubted = doubted(&operation);
        let holds = HOLDING
            .iter()
            .any(|(of, one, _)| (*of, *one) == (capability, name));
        assert_eq!(
            carries_a_secret(capability, name),
            holds || !doubted.is_empty(),
            "{capability} {name} holds {doubted:?}: a field nobody has judged goes in HARMLESS where \
             it holds no secret in any operation, and an operation in CLEARED where all of its are"
        );
    }
}

#[test]
fn an_operation_nobody_knows_is_taken_to_carry_a_secret() {
    assert!(carries_a_secret("library.curate", "made_tomorrow"));
    assert!(carries_a_secret("made.tomorrow", "transfers"));
}

#[test]
fn a_secret_an_operation_answers_is_marked_where_it_is() {
    for operation in operations() {
        let answered = operation.answered.as_value();
        let mut found = BTreeSet::new();
        fields(answered, answered, &mut found);
        for field in found.iter().filter(|field| NAMED.contains(&field.as_str())) {
            let is_marked = operation
                .secret
                .iter()
                .any(|place| place.rsplit('/').next() == Some(field));
            let holds_none = NO_SECRET.iter().any(|(of, one, named, _)| {
                (*of, *one, *named) == (operation.capability, operation.name, field)
            });
            assert!(
                is_marked != holds_none,
                "{} {} answers {field:?}, marked: {is_marked}",
                operation.capability,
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
fn each_one_cleared_is_an_operation_a_contract_declares_and_is_named_once() {
    let all = operations();
    let declared: BTreeSet<(&str, &str)> = all
        .iter()
        .map(|operation| (operation.capability, operation.name))
        .collect();
    let named: BTreeSet<(&str, &str)> = CLEARED.iter().copied().collect();
    assert_eq!(named.len(), CLEARED.len());
    assert_eq!(named.difference(&declared).next(), None);
}
