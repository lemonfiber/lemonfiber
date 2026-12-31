use std::collections::BTreeSet;

use serde_json::{json, Value};

use super::{
    is_words, may_be_a_secret, secrets, words, Handed, ASKED, DATA, DOUBTED, FIXED, SECRET,
    SECRET_IN,
};
use crate::carrying::tests::{fields, operations, HARMLESS_IN, NO_SECRET};
use crate::carrying::{carries_a_secret, HARMLESS, PLAIN};
use crate::conformance::{answers, cases, Placeholder};

/// What each field of [`DATA`] holds that answers text, where nothing says so already for the
/// operations named: its name, what it holds, and those operations. One that holds a sentence of a
/// service's is no data.
const HOLDS: &[(&str, &str, &[&str])] = &[
    (
        "approve_at",
        "an address the member opens",
        &["identity.source sign_in_by_code"],
    ),
    (
        "backdrop",
        "the path of a picture",
        &["media.serve declared", "stream.guard guarding"],
    ),
    (
        "base",
        "the path an application answers under",
        &[
            "request.intake fulfilment_targets",
            "request.intake media_server_link",
        ],
    ),
    (
        "besides",
        "the names of what is switched on",
        &["request.intake follow_arrivals"],
    ),
    (
        "by",
        "the name of an artist or an author",
        &[
            "books.curate candidate",
            "books.curate lookup",
            "books.curate request",
            "music.curate candidate",
            "music.curate lookup",
            "music.curate request",
        ],
    ),
    (
        "by",
        "the name of a service",
        &["identity.source opens_without_password"],
    ),
    (
        "carried",
        "the names of hosts",
        &["request.intake route_out"],
    ),
    ("certification", "a rating", &["request.intake detail"]),
    (
        "completed",
        "a folder",
        &["library.curate download_clients"],
    ),
    (
        "cover",
        "the address of a picture",
        &[
            "books.curate candidate",
            "books.curate lookup",
            "books.curate request",
            "music.curate candidate",
            "music.curate lookup",
            "music.curate request",
        ],
    ),
    (
        "daily",
        "a date and a number for each day",
        &["download.usenet accounts"],
    ),
    ("domain", "the name of a host", &["indexer.proxy solve"]),
    (
        "download_id",
        "an id",
        &["library.curate downloading", "library.curate queue"],
    ),
    (
        "exempt",
        "paths",
        &["media.serve declared", "stream.guard guarding"],
    ),
    ("expires_on", "a date", &["download.usenet accounts"]),
    (
        "field",
        "the name of a field",
        &[
            "library.curate download_clients",
            "media.serve declared",
            "stream.guard guarding",
        ],
    ),
    (
        "filter",
        "the name of a filter",
        &[
            "release.announce held",
            "release.announce last_matched",
            "release.announce replay",
        ],
    ),
    (
        "formats",
        "the names of formats",
        &["library.curate matched", "quality.sync intended"],
    ),
    ("hosts", "the names of hosts", &["dashboard.show panels"]),
    ("icon", "the name of a picture", &["dashboard.show panels"]),
    (
        "known_at",
        "a path",
        &["media.serve declared", "stream.guard guarding"],
    ),
    ("native", "the name of an API", &["invite.decline held"]),
    (
        "next",
        "the place of the next page",
        &["books.curate lookup", "music.curate lookup"],
    ),
    (
        "on",
        "the names of what is switched on",
        &["request.intake follow_arrivals"],
    ),
    (
        "parameter",
        "the name of a parameter",
        &["media.serve declared", "stream.guard guarding"],
    ),
    (
        "parameters",
        "the names of parameters",
        &["media.serve declared", "stream.guard guarding"],
    ),
    (
        "pattern",
        "a pattern paths are matched with",
        &["media.serve declared", "stream.guard guarding"],
    ),
    (
        "playlist",
        "a path",
        &["media.serve declared", "stream.guard guarding"],
    ),
    (
        "poster",
        "the path of a picture",
        &["media.serve declared", "stream.guard guarding"],
    ),
    (
        "poster",
        "the address of a picture",
        &["request.intake detail", "request.intake search"],
    ),
    (
        "profile",
        "the name of a profile",
        &["library.curate records"],
    ),
    (
        "protocol",
        "the name of an API",
        &["indexer.search proxies"],
    ),
    (
        "queued",
        "an id",
        &["library.curate downloading", "library.curate stuck_items"],
    ),
    (
        "refused",
        "paths",
        &["media.serve declared", "stream.guard guarding"],
    ),
    (
        "schemes",
        "the names of schemes",
        &["media.serve declared", "stream.guard guarding"],
    ),
    (
        "shape",
        "a pattern an id is matched with",
        &["media.serve declared", "stream.guard guarding"],
    ),
    (
        "sound",
        "the name of a sound",
        &["request.intake reachable"],
    ),
    (
        "source",
        "the name of a source",
        &["torrent.crossseed matches"],
    ),
    (
        "space",
        "the name of a kind of id",
        &["media.serve declared", "stream.guard guarding"],
    ),
    (
        "state",
        "one word of the service's own for a stage",
        &["library.curate queue"],
    ),
    (
        "status",
        "one word of the service's own for how it goes",
        &["library.curate queue"],
    ),
    (
        "stream",
        "a path, or a pattern an id is matched with",
        &["media.serve declared", "stream.guard guarding"],
    ),
    ("tags", "the names of tags", &["indexer.search proxies"]),
    (
        "user_agent",
        "the name of a browser",
        &["indexer.proxy solve"],
    ),
    (
        "uuid",
        "an id",
        &["media.serve account", "request.gate admitted"],
    ),
    (
        "watches",
        "the names of what is watched",
        &["status.watch provision", "status.watch provision_all"],
    ),
];

fn found(answer: &Value) -> BTreeSet<String> {
    let mut answer = answer.clone();
    words("download.usenet", "accounts", &mut answer)
        .into_iter()
        .map(|text| text.clone())
        .collect()
}

/// Each field of `schema`, a part of `root`, that answers one of a few fixed values.
fn fixed(schema: &Value, root: &Value, name: &str, within: &[&str], into: &mut BTreeSet<String>) {
    let Value::Object(held) = schema else {
        return;
    };
    if held.contains_key("enum") || held.contains_key("const") {
        into.insert(name.to_owned());
    }
    if let Some(at) = held.get("$ref").and_then(Value::as_str) {
        if !within.contains(&at) {
            let named = root.pointer(at.trim_start_matches('#'));
            let within = [within, &[at]].concat();
            fixed(named.unwrap_or(&Value::Null), root, name, &within, into);
        }
    }
    let properties = held.get("properties").and_then(Value::as_object);
    for (field, one) in properties.into_iter().flatten() {
        fixed(one, root, field, within, into);
    }
    for one in ["items", "additionalProperties"]
        .iter()
        .filter_map(|each| held.get(*each))
    {
        fixed(one, root, name, within, into);
    }
    for one in ["anyOf", "oneOf", "allOf", "prefixItems"]
        .iter()
        .filter_map(|each| held.get(*each).and_then(Value::as_array))
        .flatten()
    {
        fixed(one, root, name, within, into);
    }
}

#[test]
fn a_field_nobody_has_named_is_words_wherever_it_stands() {
    let answer = json!([{
        "name": "a name",
        "made_tomorrow": "one",
        "standing": { "trouble": "two", "made_tomorrow": ["three", { "why": "four" }] },
        "host": { "made_tomorrow": { "deeper": "five" } },
        "count": 7,
    }]);
    let said: BTreeSet<String> = ["one", "two", "three", "four", "five"]
        .map(str::to_owned)
        .into();
    assert_eq!(found(&answer), said);
}

#[test]
fn a_text_that_is_the_whole_answer_or_a_list_of_them_is_none() {
    assert!(found(&json!("a key")).is_empty());
    assert!(found(&json!(["one", "two"])).is_empty());
    assert!(found(&Value::Null).is_empty());
}

#[test]
fn a_fixed_value_and_a_secret_asked_for_are_never_words() {
    for operation in operations() {
        let answered = operation.answered.as_value();
        let mut kept = BTreeSet::new();
        fixed(answered, answered, "", &[], &mut kept);
        kept.extend(
            operation
                .secret
                .iter()
                .filter_map(|place| place.rsplit('/').find(|step| *step != "*"))
                .map(str::to_owned),
        );
        for field in kept.iter().filter(|field| !field.is_empty()) {
            assert!(
                !is_words(operation.capability, operation.name, field),
                "{} {} answers {field:?}, which holds no words: name it in DATA",
                operation.capability,
                operation.name
            );
        }
    }
}

#[test]
fn no_name_stands_twice_and_a_field_of_fixed_values_is_words_elsewhere() {
    let named: BTreeSet<&&str> = DATA.iter().collect();
    assert_eq!(named.len(), DATA.len());
    assert!(DATA.iter().all(|name| !HARMLESS.contains(name)));
    for (capability, operation, name) in FIXED {
        assert!(!is_words(capability, operation, name));
        assert!(is_words("made.tomorrow", operation, name));
    }
}

/// Whether `among` says what `field` holds in the operation `asked`.
fn is_said(among: &[(&str, &str, &[&str])], field: &str, asked: &str) -> bool {
    among
        .iter()
        .any(|(named, _, operations)| *named == field && operations.contains(&asked))
}

#[test]
fn every_text_kept_as_data_says_what_it_holds_and_every_name_is_answered() {
    let (mut answered, mut held) = (BTreeSet::new(), 0);
    for operation in operations() {
        let schema = operation.answered.as_value();
        let asked = format!("{} {}", operation.capability, operation.name);
        let mut texts = BTreeSet::new();
        fields(schema, schema, &mut texts);
        for field in texts.iter().filter(|field| DATA.contains(&field.as_str())) {
            let is_marked = operation
                .secret
                .iter()
                .any(|place| place.rsplit('/').next() == Some(field.as_str()));
            let is_held = is_said(HOLDS, field, &asked);
            held += usize::from(is_held);
            assert!(
                is_marked
                    || is_held
                    || is_said(NO_SECRET, field, &asked)
                    || is_said(HARMLESS_IN, field, &asked),
                "{asked} answers {field:?}, kept as data: say in HOLDS what it holds, or take it \
                 off DATA where that is a sentence of a service's"
            );
        }
        answered.extend(texts);
        fixed(schema, schema, "", &[], &mut answered);
    }
    let named: usize = HOLDS
        .iter()
        .map(|(_, _, operations)| operations.len())
        .sum();
    assert_eq!(held, named, "HOLDS names a field no operation answers");
    for name in DATA {
        assert!(answered.contains(*name), "no operation answers {name:?}");
    }
}

#[test]
fn what_an_operation_is_asked_with_may_be_a_secret_unless_it_is_named() {
    let asked = json!({
        "login": { "host": "news.example", "username": "someone", "password": "one" },
        "made_tomorrow": ["two"],
        "category": { "field": "tvCategory", "value": "tv" },
        "check": "http://sabnzbd:8080",
        "port": 563,
        "kind": "tv",
    });
    let found: BTreeSet<Handed<'_>> = secrets("download.usenet", "set_provider", &asked)
        .into_iter()
        .collect();
    assert_eq!(
        found,
        [
            Handed::Secret("one"),
            Handed::Doubted("http://sabnzbd:8080"),
            Handed::Doubted("someone"),
            Handed::Doubted("two"),
        ]
        .into()
    );
}

#[test]
fn a_fixed_value_an_operation_is_asked_with_is_never_taken_for_a_secret() {
    for operation in operations() {
        if !carries_a_secret(operation.capability, operation.name) {
            continue;
        }
        let asked = operation.asked.as_value();
        let mut kept = BTreeSet::new();
        fixed(asked, asked, "", &[], &mut kept);
        for field in kept.iter().filter(|field| !field.is_empty()) {
            assert!(
                !may_be_a_secret(field),
                "{} {} is asked with {field:?}, one of a few fixed values: name it in ASKED",
                operation.capability,
                operation.name
            );
        }
    }
    assert!(DOUBTED
        .iter()
        .all(|name| DATA.contains(name) && !SECRET.contains(name)));
    for name in ASKED {
        assert!(![HARMLESS, PLAIN, DATA]
            .iter()
            .any(|named| named.contains(name)));
    }
}

/// Whether `text` stands for a secret: one made for the case or held for its upstream, or what an
/// earlier answer holds at a place `marked`.
fn is_filled_with_a_secret(text: &str, marked: &BTreeSet<(String, &str)>) -> bool {
    match Placeholder::read(text) {
        Some(Placeholder::Minted) => true,
        Some(Placeholder::Upstream(field) | Placeholder::MintedUpstream(field)) => {
            field == "password"
        }
        Some(Placeholder::Answered { case, pointer }) => marked
            .iter()
            .any(|(answered, place)| *answered == case && *place == pointer),
        _ => false,
    }
}

fn texts(value: &Value) -> Vec<&str> {
    match value {
        Value::String(text) => vec![text],
        Value::Array(items) => items.iter().flat_map(texts).collect(),
        Value::Object(fields) => fields.values().flat_map(texts).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn a_field_filled_with_a_secret_an_earlier_answer_held_is_always_told() {
    let marked: BTreeSet<(String, &str)> = operations()
        .iter()
        .flat_map(|operation| {
            let case = format!(
                "{}@{}/{}",
                operation.capability,
                operation.major,
                answers(operation.name)
            );
            operation
                .secret
                .iter()
                .map(move |place| (case.clone(), *place))
        })
        .collect();
    let mut told = BTreeSet::new();
    for capability in crate::capabilities::all() {
        for case in cases(&capability) {
            let (of, name) = (case.operation.capability, case.operation.name);
            let handed = secrets(of, name, &case.asks);
            for text in texts(&case.asks) {
                if is_filled_with_a_secret(text, &marked) {
                    assert!(
                        carries_a_secret(of, name)
                            && handed.iter().any(|one| {
                                *one == Handed::Secret(text) || *one == Handed::Doubted(text)
                            }),
                        "{of} {name} is asked with {text}, and the masking is not told"
                    );
                    told.insert((of, name));
                }
            }
        }
    }
    assert!(told.contains(&("identity.source", "signed_by_code")));
    for (capability, operation, field) in SECRET_IN {
        let asked = json!([{ *field: "a value" }]);
        let handed = secrets(capability, operation, &asked);
        assert!(
            handed == [Handed::Secret("a value")],
            "{capability} {operation}"
        );
        assert!(carries_a_secret(capability, operation));
    }
}
