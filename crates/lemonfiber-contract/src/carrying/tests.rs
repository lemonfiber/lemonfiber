use std::collections::BTreeSet;

use serde_json::Value;

use super::{carries_a_secret, presents_nothing, CLEARED, HARMLESS};
use crate::Operation;

/// Each field that takes text and holds no secret in the operations named, which it may in another:
/// its name, what it holds, and those operations.
pub(crate) const HARMLESS_IN: &[(&str, &str, &[&str])] = &[
    (
        "answer",
        "whether an outside service was asked, or why not",
        &["owner.claim opt_out"],
    ),
    (
        "codes",
        "the codes of languages",
        &[
            "subtitles.fetch held_languages",
            "subtitles.fetch languages",
        ],
    ),
    (
        "codes",
        "which one-time codes were used, and no code",
        &["invite.decline claims"],
    ),
    (
        "key",
        "the name of a file",
        &["proxy.front apply", "proxy.front routing"],
    ),
    (
        "pin",
        "the fingerprint of a certificate",
        &[
            "library.curate events",
            "media.serve events",
            "media.serve serve_tls",
            "metrics.render provision",
        ],
    ),
    (
        "query",
        "a question to a store of measurements",
        &["metrics.render dashboards", "metrics.render provision"],
    ),
    (
        "query",
        "the name of a parameter",
        &[
            "media.serve declared",
            "stream.guard guard",
            "stream.guard guarding",
        ],
    ),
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

/// Each operation with harmless fields alone that is not cleared, by its capability, and why: an
/// adapter reads for it what may hold a secret that is not what it signs in with.
const HOLDING: &[(&str, &str, &str)] = &[
    (
        "owner.claim",
        "claimed_by",
        "the adapter shows an outside service the token the owner claimed with",
    ),
    (
        "owner.claim",
        "opt_out",
        "the adapter shows an outside service the token the owner claimed with",
    ),
    (
        "proxy.front",
        "apply",
        "a file somebody changed may hold a password, which its proxy may quote",
    ),
    (
        "proxy.front",
        "routing",
        "a file somebody changed may hold a password, which its proxy may quote",
    ),
    (
        "release.announce",
        "filters",
        "a filter read back holds the token it asks the adapter with",
    ),
    (
        "release.announce",
        "reload",
        "a filter read back holds the token it asks the adapter with",
    ),
    (
        "request.intake",
        "end_sessions",
        "the adapter reads settings the upstream keeps its keys in",
    ),
    (
        "request.intake",
        "tell",
        "the adapter writes back settings the upstream keeps its key in",
    ),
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
    (
        "status.watch",
        "check_in",
        "the adapter reads what it keeps the tokens of heartbeats in",
    ),
    (
        "status.watch",
        "retire",
        "the adapter reads what it keeps the tokens of heartbeats in",
    ),
];

/// Each name of a field that is answered as text and holds no secret, whatever operation it is in.
const HARMLESS_ANSWERED: &[&str] = &[
    "application",
    "approve_at",
    "backdrop",
    "base",
    "besides",
    "by",
    "carried",
    "certification",
    "completed",
    "cover",
    "daily",
    "description",
    "difference",
    "domain",
    "download_id",
    "exempt",
    "expires_on",
    "field",
    "filter",
    "formats",
    "hosts",
    "icon",
    "known_at",
    "missing",
    "native",
    "next",
    "on",
    "parameter",
    "parameters",
    "pattern",
    "playlist",
    "poster",
    "profile",
    "protocol",
    "queued",
    "refused",
    "schemes",
    "shape",
    "sound",
    "source",
    "space",
    "state",
    "status",
    "stream",
    "tags",
    "user_agent",
    "uuid",
    "watches",
];

/// Each field of an answer that holds no secret where it is and may elsewhere: its name, what it
/// holds, and the operations it does in.
pub(crate) const NO_SECRET: &[(&str, &str, &[&str])] = &[
    ("accounts", "an id of each", &["invite.decline held"]),
    (
        "adapter",
        "an address without an account",
        &["stream.guard guarding"],
    ),
    (
        "address",
        "an address without an account",
        &["invite.decline held", "request.gate admitted"],
    ),
    (
        "base_url",
        "an address without an account",
        &["indexer.search applications"],
    ),
    (
        "check",
        "an address answered without a key",
        &["dashboard.show panels"],
    ),
    ("credential", "a digest", &["request.gate admitted"]),
    (
        "detail",
        "what a service says of a client it holds",
        &["library.curate test_download_clients"],
    ),
    (
        "direct",
        "a path that names a live stream",
        &["media.serve tune"],
    ),
    (
        "direct",
        "the names of hosts",
        &["request.intake route_out"],
    ),
    ("from", "the address of a client", &["stream.guard tried"]),
    (
        "header",
        "the name of a header",
        &["media.serve declared", "stream.guard guarding"],
    ),
    (
        "headers",
        "the names of headers",
        &["media.serve declared", "stream.guard guarding"],
    ),
    ("kept_out", "a digest of each", &["stream.guard guarding"]),
    (
        "key",
        "a digest",
        &["invite.decline held", "stream.guard tried"],
    ),
    (
        "link",
        "an address a browser is sent to",
        &["dashboard.show panels"],
    ),
    ("link", "the path of a file", &["torrent.crossseed matches"]),
    (
        "message",
        "what a service says of a download",
        &["library.curate queue"],
    ),
    ("page", "a name", &["dashboard.show panels"]),
    (
        "page",
        "a page fetched without an account",
        &["indexer.proxy solve"],
    ),
    ("pass", "an address", &["stream.guard guarding"]),
    (
        "pins",
        "a digest of each",
        &["invite.decline held", "request.gate admitted"],
    ),
    (
        "proxy",
        "an address without an account",
        &["request.intake route_out", "stream.guard guarding"],
    ),
    (
        "pushbullet",
        "the place of what is marked",
        &["request.intake reachable"],
    ),
    (
        "pushover",
        "the place of what is marked",
        &["request.intake reachable"],
    ),
    (
        "release",
        "a name or a digest",
        &[
            "library.curate downloading",
            "library.curate stuck_items",
            "release.announce held",
        ],
    ),
    (
        "session",
        "an id no request is let in by",
        &["media.serve sessions"],
    ),
    (
        "token",
        "a digest",
        &[
            "invite.decline claims",
            "invite.decline lapses",
            "invite.decline refusals",
        ],
    ),
    ("tokens", "a digest of each", &["request.gate admitted"]),
    (
        "transcoded",
        "a path that names a live stream",
        &["media.serve tune"],
    ),
    (
        "trouble",
        "what a provider says of an account",
        &["download.usenet accounts"],
    ),
    (
        "upstream",
        "an address without an account",
        &["stream.guard guarding"],
    ),
    (
        "url",
        "an address without an account",
        &[
            "dashboard.show panels",
            "indexer.pull aggregators",
            "indexer.search aggregators",
            "indexer.search feeds",
            "indexer.search proxies",
            "indexer.source torznab",
        ],
    ),
    (
        "url",
        "the address of a page fetched without an account",
        &["indexer.proxy solve"],
    ),
    (
        "username",
        "the name of an account",
        &[
            "download.usenet accounts",
            "media.serve account",
            "request.gate admitted",
        ],
    ),
    (
        "value",
        "the category of a download",
        &["library.curate download_clients"],
    ),
    (
        "value",
        "how a header is written",
        &["media.serve declared", "stream.guard guarding"],
    ),
    (
        "why",
        "a reason in words",
        &[
            "identity.source opens_without_password",
            "quality.sync intended",
            "release.announce destinations",
            "release.announce held",
            "release.announce replay",
            "request.intake follow_arrivals",
            "status.watch provision",
            "status.watch provision_all",
            "status.watch reachable",
            "subtitles.fetch fetch",
            "subtitles.fetch flag",
            "subtitles.fetch providers",
            "torrent.crossseed credentials",
            "torrent.crossseed matches",
            "torrent.crossseed pass",
        ],
    ),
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
pub(crate) fn fields(schema: &Value, root: &Value, found: &mut BTreeSet<String>) -> bool {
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
        Value::Array(held) => {
            let mut is_marked = false;
            for one in held {
                is_marked |= fields(one, root, found);
            }
            is_marked
        }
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
        .filter(|field| {
            !HARMLESS.contains(&field.as_str())
                && !is_harmless_in(field, operation.capability, operation.name)
        })
        .collect();
    doubted.extend(is_whole.then(|| "the whole answer".to_owned()));
    doubted.extend((is_marked || !operation.secret.is_empty()).then(|| "a mark".to_owned()));
    doubted
}

fn is_harmless_in(field: &str, capability: &str, operation: &str) -> bool {
    let asked = format!("{capability} {operation}");
    HARMLESS_IN
        .iter()
        .any(|(named, _, operations)| *named == field && operations.contains(&asked.as_str()))
}

pub(crate) fn operations() -> Vec<Operation> {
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
fn every_text_an_operation_answers_is_judged_and_marked_where_it_holds_a_secret() {
    let mut judged = BTreeSet::new();
    for operation in operations() {
        let answered = operation.answered.as_value();
        let asked = format!("{} {}", operation.capability, operation.name);
        let mut found = BTreeSet::new();
        fields(answered, answered, &mut found);
        for field in found {
            let is_marked = operation
                .secret
                .iter()
                .any(|place| place.rsplit('/').next() == Some(field.as_str()));
            let is_judged = NO_SECRET.iter().any(|(named, _, operations)| {
                *named == field && operations.contains(&asked.as_str())
            });
            let is_harmless = HARMLESS.contains(&field.as_str())
                || HARMLESS_ANSWERED.contains(&field.as_str())
                || is_harmless_in(&field, operation.capability, operation.name);
            assert!(
                is_marked || is_judged != is_harmless,
                "{asked} answers {field:?}: mark it as a secret where it holds one, and say in \
                 NO_SECRET what it holds where it holds none"
            );
            assert!(!(is_marked && is_judged), "{asked} {field:?} is both");
            if is_judged {
                judged.insert((field, asked.clone()));
            }
        }
    }
    let named: usize = NO_SECRET
        .iter()
        .map(|(_, _, operations)| operations.len())
        .sum();
    assert_eq!(
        judged.len(),
        named,
        "NO_SECRET names a field no operation answers"
    );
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

#[test]
fn a_parameter_that_holds_a_token_elsewhere_is_harmless_by_its_value_alone() {
    assert!(presents_nothing("t", "search") && presents_nothing("t", "caps"));
    assert!(!presents_nothing("t", "26719a1196d2a940705a59634eb18eab"));
    assert!(!presents_nothing("apikey", "search"));
    assert!(presents_nothing("Limit", "50") && presents_nothing("any", "true"));
}
