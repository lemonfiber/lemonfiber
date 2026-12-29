use std::collections::BTreeSet;

use lemonfiber_ports::service::SINCE;
use serde_json::{json, Value};

use super::{ahead, Ahead};
use crate::schema::{referred, ALL_OF, ANY_OF, ITEMS, ONE_OF, OTHERS, PROPERTIES, REFERENCE};

/// One field dated after its major was published, in a request holding nothing else.
struct Dated {
    asked: Value,
    since: u32,
}

/// The minor `schema` is dated at.
fn dated(schema: &Value) -> Option<u32> {
    schema
        .get(SINCE)
        .and_then(Value::as_u64)
        .and_then(|since| u32::try_from(since).ok())
}

/// Every dated field `schema` of `root` describes, each in a request `within` makes of it.
fn every(
    schema: &Value,
    root: &Value,
    followed: &BTreeSet<String>,
    within: &dyn Fn(Value) -> Value,
    found: &mut Vec<Dated>,
) {
    if let Some(reference) = schema.get(REFERENCE).and_then(Value::as_str) {
        let mut followed = followed.clone();
        if followed.insert(reference.to_owned()) {
            if let Some(held) = referred(root, reference, 0) {
                every(held, root, &followed, within, found);
            }
        }
    }
    let properties = schema.get(PROPERTIES).and_then(Value::as_object);
    for (name, described) in properties.into_iter().flatten() {
        let named = |value: Value| within(json!({ name.as_str(): value }));
        if let Some(since) = dated(described) {
            found.push(Dated {
                asked: named(json!(true)),
                since,
            });
        }
        every(described, root, followed, &named, found);
    }
    if let Some(item) = schema.get(ITEMS) {
        every(item, root, followed, &|value| within(json!([value])), found);
    }
    if let Some(held) = schema.get(OTHERS) {
        let named = |value: Value| within(json!({ "any": value }));
        every(held, root, followed, &named, found);
    }
    for combined in [ALL_OF, ANY_OF, ONE_OF] {
        let forms = schema.get(combined).and_then(Value::as_array);
        for form in forms.into_iter().flatten() {
            if let Some(since) = dated(form) {
                found.push(Dated {
                    asked: within(json!("text")),
                    since,
                });
            }
            every(form, root, followed, within, found);
        }
    }
}

#[test]
fn every_dated_field_of_every_contract_is_ahead_below_its_minor_and_not_at_it() {
    let mut held = BTreeSet::new();
    for capability in crate::capabilities::all() {
        for operation in &capability.operations {
            let root = operation.asked.as_value();
            let mut found = Vec::new();
            every(root, root, &BTreeSet::new(), &|value| value, &mut found);
            for one in found {
                let named = format!("{}/{}: {}", capability.name, operation.name, one.asked);
                let below = ahead(&one.asked, root, one.since.saturating_sub(1));
                assert_eq!(
                    below.map(|ahead| ahead.since),
                    Some(u64::from(one.since)),
                    "{named}"
                );
                assert_eq!(ahead(&one.asked, root, one.since), None, "{named}");
                held.insert(capability.name);
            }
        }
    }
    for expected in [
        "identity.source",
        "indexer.search",
        "invite.decline",
        "library.curate",
        "stream.guard",
        "subtitles.fetch",
    ] {
        assert!(
            held.contains(expected),
            "{expected} dates nothing it is asked"
        );
    }
}

#[test]
fn what_is_ahead_is_named_by_where_it_is_in_the_request() {
    let root = json!({ PROPERTIES: {
        "all": { ITEMS: { PROPERTIES: { "new": { SINCE: 4 }, "old": {} } } },
    } });
    let asked = json!({ "all": [{ "old": 1 }, { "old": 1, "new": null }], "unknown": 2 });
    let named = Some(Ahead {
        field: "all.new".to_owned(),
        since: 4,
    });
    assert_eq!(ahead(&asked, &root, 3), named);
    assert_eq!(ahead(&asked, &root, 4), None);
}

#[test]
fn an_integer_is_not_ahead_where_only_its_text_form_was_added_later() {
    let root = json!({ PROPERTIES: {
        "id": { ANY_OF: [{ "type": "string", SINCE: 3 }, { "type": "integer" }] },
    } });
    assert_eq!(ahead(&json!({ "id": 7 }), &root, 0), None);
    assert!(ahead(&json!({ "id": "7" }), &root, 0).is_some());
    assert_eq!(ahead(&json!({ "id": "7" }), &root, 3), None);
}

#[test]
fn what_a_map_holds_is_held_to_the_minor_too() {
    let root = json!({ OTHERS: { PROPERTIES: { "new": { SINCE: 2 } } } });
    let asked = json!({ "whichever": { "new": 1 } });
    assert_eq!(
        ahead(&asked, &root, 1).map(|ahead| ahead.field),
        Some("whichever.new".to_owned())
    );
    assert_eq!(ahead(&asked, &root, 2), None);
}

#[test]
fn text_is_ahead_only_where_every_form_of_it_was_added_later() {
    let root = json!({
        "$defs": { "Id": { ANY_OF: [{ "type": "string", SINCE: 3 }, { "type": "integer" }] } },
        PROPERTIES: {
            "maybe": { ANY_OF: [{ REFERENCE: "#/$defs/Id" }, { "type": "null" }] },
            "either": { ANY_OF: [{ "type": "string", SINCE: 3 }, { "type": "string" }] },
        },
    });
    assert!(ahead(&json!({ "maybe": "7" }), &root, 2).is_some());
    assert_eq!(ahead(&json!({ "maybe": "7" }), &root, 3), None);
    assert_eq!(ahead(&json!({ "maybe": 7 }), &root, 0), None);
    assert_eq!(ahead(&json!({ "either": "7" }), &root, 0), None);
}
