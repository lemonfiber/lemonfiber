//! The contract written as the directory it is committed as, from contracts built here.

use std::collections::BTreeMap;

use axum::http::Method;
use schemars::Schema;
use serde_json::{Value, json};

use lemonfiber_api::contract::{Contract, Events, INDEX, Said};
use lemonfiber_api::events::wire::{Audience, Nature};
use lemonfiber_api::routing::Route;

/// A contract holding only the kinds given, each as the schema given.
fn holding(kinds: &[(&str, Value)]) -> Contract {
    Contract {
        api_version: 7,
        actions: Vec::new(),
        bodies: BTreeMap::new(),
        events: Events {
            heartbeat_seconds: 15,
            kinds: BTreeMap::new(),
        },
        key_callable: Vec::new(),
        kinds: kinds
            .iter()
            .map(|(kind, schema)| {
                let Ok(schema) = Schema::try_from(schema.clone()) else {
                    unreachable!("every schema here is an object");
                };
                ((*kind).to_owned(), schema)
            })
            .collect(),
        reads: Vec::new(),
        routes: Vec::new(),
        refusals: [("ADMIT-4", 403), ("ADMIT-10", 400), ("LIFE-14", 409)]
            .into_iter()
            .map(|(code, status)| {
                (
                    code.to_owned(),
                    lemonfiber_api::contract::Listed {
                        name: "A_REFUSAL",
                        status,
                        description: "Raised when a request is refused.",
                    },
                )
            })
            .collect(),
        examples: lemonfiber_api::contract::example::Examples::default(),
        household_words: None,
    }
}

/// `value` with whatever sits at `pointer` replaced by `with`.
fn replaced(mut value: Value, pointer: &str, with: Value) -> Value {
    if let Some(slot) = value.pointer_mut(pointer) {
        *slot = with;
    }
    value
}

/// The one fault a refusal names, or nothing where it names none or several.
fn only(faults: &[String]) -> &str {
    match faults {
        [one] => one,
        _ => "",
    }
}

/// One file of the directory, parsed.
fn file(files: &BTreeMap<String, String>, path: &str) -> Value {
    files
        .get(path)
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default()
}

const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";

/// A kind whose payload is `Remedy`, which refers on to `Code`.
fn carrying_remedy() -> Value {
    json!({
        "$schema": DIALECT,
        "properties": { "data": { "$ref": "#/$defs/Remedy" } },
        "$defs": {
            "Remedy": { "properties": { "code": { "$ref": "#/$defs/Code" } } },
            "Code": { "type": "string" }
        }
    })
}

#[test]
fn a_definition_two_kinds_carry_is_written_once_and_reached_from_both() {
    let contract = holding(&[("doctor", carrying_remedy()), ("repair", carrying_remedy())]);
    let Ok(files) = contract.files() else {
        unreachable!("two kinds agreeing on a definition is the ordinary case");
    };

    let defs: Vec<&String> = files
        .keys()
        .filter(|path| path.starts_with("defs/"))
        .collect();
    assert_eq!(defs, ["defs/Code.json", "defs/Remedy.json"]);
    for kind in ["kinds/doctor.json", "kinds/repair.json"] {
        let envelope = file(&files, kind);
        assert_eq!(
            envelope.pointer("/properties/data/$ref"),
            Some(&json!("../defs/Remedy.json"))
        );
        assert_eq!(
            envelope.get("$defs"),
            None,
            "{kind} still carries its definitions"
        );
    }
}

#[test]
fn a_definition_reaches_another_by_its_file_name_and_names_its_dialect() {
    let Ok(files) = holding(&[("doctor", carrying_remedy())]).files() else {
        unreachable!("one kind cannot disagree with itself");
    };
    let remedy = file(&files, "defs/Remedy.json");

    assert_eq!(
        remedy.pointer("/properties/code/$ref"),
        Some(&json!("Code.json"))
    );
    assert_eq!(remedy.get("$schema"), Some(&json!(DIALECT)));
}

#[test]
fn the_index_carries_the_version_and_names_every_other_file() {
    let Ok(files) = holding(&[("doctor", carrying_remedy())]).files() else {
        unreachable!("one kind cannot disagree with itself");
    };
    let index = file(&files, INDEX);

    assert_eq!(
        index,
        json!({
            "api_version": 7,
            "actions": {},
            "bodies": {},
            "events": { "heartbeat_seconds": 15, "kinds": {} },
            "examples": { "actions": {}, "kinds": {} },
            "key_callable": "key-callable.json",
            "kinds": { "doctor": "kinds/doctor.json" },
            "reads": "reads.json",
            "routes": {},
            "refusals": {
                "ADMIT": "refusals/ADMIT.json",
                "LIFE": "refusals/LIFE.json"
            }
        })
    );
    for named in [
        "key-callable.json",
        "reads.json",
        "refusals/ADMIT.json",
        "refusals/LIFE.json",
        "kinds/doctor.json",
    ] {
        assert!(
            files.contains_key(named),
            "the index names {named} and nothing wrote it"
        );
    }
    assert!(
        files
            .get("refusals/LIFE.json")
            .is_some_and(|listed| listed.contains("LIFE-14") && !listed.contains("ADMIT"))
    );
}

/// A route served at `method` and `path`, taking no body and answering with no kind.
fn route(method: Method, path: &'static str) -> Route {
    Route {
        method,
        path,
        body: false,
        kinds: Vec::new(),
    }
}

#[test]
fn the_routes_are_listed_a_file_per_path_with_every_method_served_there() {
    let mut contract = holding(&[]);
    contract.routes = vec![
        route(Method::GET, "/api/jobs/{job}"),
        route(Method::GET, "/api/keys"),
        route(Method::DELETE, "/api/jobs/{job}"),
    ];
    let Ok(files) = contract.files() else {
        unreachable!("two paths named apart cannot collide");
    };

    assert_eq!(
        file(&files, INDEX).get("routes"),
        Some(&json!({
            "/api/jobs/{job}": "routes/jobs-job.json",
            "/api/keys": "routes/keys.json"
        }))
    );
    assert_eq!(
        file(&files, "routes/jobs-job.json"),
        json!([
            { "method": "GET", "path": "/api/jobs/{job}", "body": false, "kinds": [] },
            { "method": "DELETE", "path": "/api/jobs/{job}", "body": false, "kinds": [] }
        ])
    );
    assert_eq!(
        file(&files, "routes/keys.json"),
        json!([{ "method": "GET", "path": "/api/keys", "body": false, "kinds": [] }])
    );
}

#[test]
fn two_paths_one_file_would_hold_are_refused_by_name() {
    let mut contract = holding(&[]);
    contract.routes = vec![
        route(Method::GET, "/api/keys/claim"),
        route(Method::GET, "/api/keys-claim"),
    ];

    let Err(faults) = contract.files() else {
        unreachable!("one file cannot hold two paths apart");
    };
    assert_eq!(
        only(&faults),
        "/api/keys-claim and /api/keys/claim would both be listed in routes/keys-claim.json"
    );
}

#[test]
fn a_definition_two_kinds_describe_differently_is_refused_by_name() {
    let other = replaced(
        carrying_remedy(),
        "/$defs/Code",
        json!({ "type": "integer" }),
    );
    let refused = holding(&[("doctor", carrying_remedy()), ("repair", other)]).files();

    let Err(faults) = refused else {
        unreachable!("one file cannot hold two shapes");
    };
    assert!(only(&faults).starts_with("Code is described"), "{faults:?}");
}

#[test]
fn a_reference_to_anything_but_a_definition_beside_it_is_refused() {
    let reaching = replaced(
        carrying_remedy(),
        "/properties/data",
        json!({ "$ref": "#/$defs/Remedy/properties/code" }),
    );
    let refused = holding(&[("doctor", reaching)]).files();

    let Err(faults) = refused else {
        unreachable!("a path into a definition has no file to point at");
    };
    assert!(
        only(&faults).contains("#/$defs/Remedy/properties/code"),
        "{faults:?}"
    );
}

#[test]
fn kinds_written_in_two_dialects_are_refused() {
    let older = replaced(
        carrying_remedy(),
        "/$schema",
        json!("http://json-schema.org/draft-07/schema#"),
    );
    let refused = holding(&[("doctor", carrying_remedy()), ("repair", older)]).files();

    let Err(faults) = refused else {
        unreachable!("a shared definition cannot name two dialects");
    };
    assert!(
        only(&faults).starts_with("kinds/repair.json is written in"),
        "{faults:?}"
    );
}

#[test]
fn a_definition_names_no_dialect_where_no_kind_does() {
    let mut bare = carrying_remedy();
    if let Some(object) = bare.as_object_mut() {
        object.remove("$schema");
    }
    let Ok(files) = holding(&[("doctor", bare)]).files() else {
        unreachable!("one kind cannot disagree with itself");
    };

    assert_eq!(file(&files, "defs/Code.json"), json!({ "type": "string" }));
}

/// A body is written under its route, its definitions moved beside the kinds' and
/// pointed at there, and the index names the file by the route.
#[test]
fn a_body_is_filed_under_its_route_with_its_definitions_shared() {
    let mut contract = holding(&[("doctor", carrying_remedy())]);
    let Ok(body) = Schema::try_from(json!({
        "type": "object",
        "properties": { "choice": { "$ref": "#/$defs/Choice" } },
        "$defs": { "Choice": { "type": "string", "enum": ["resume"] } }
    })) else {
        unreachable!("the body is an object");
    };
    contract
        .bodies
        .insert("/api/setup/recover".to_owned(), body);
    let Ok(files) = contract.files() else {
        unreachable!("one body cannot disagree with itself");
    };
    let index = file(&files, INDEX);
    assert_eq!(
        index.pointer("/bodies/~1api~1setup~1recover"),
        Some(&json!("bodies/setup-recover.json"))
    );
    let written = file(&files, "bodies/setup-recover.json");
    assert_eq!(
        written.pointer("/properties/choice/$ref"),
        Some(&json!("../defs/Choice.json"))
    );
    assert!(files.contains_key("defs/Choice.json"));
}

/// `contract` saying one kind of event, in the envelope `schema` describes.
fn saying(mut contract: Contract, kind: &str, schema: Value) -> Contract {
    let Ok(schema) = Schema::try_from(schema) else {
        unreachable!("every schema here is an object");
    };
    contract.events.kinds.insert(
        kind.to_owned(),
        Said {
            nature: Nature::Record,
            audience: Audience::Operator,
            schema,
        },
    );
    contract
}

#[test]
fn an_event_is_listed_in_the_index_at_the_file_its_kind_is_described_in() {
    let contract = saying(
        holding(&[("alert", carrying_remedy())]),
        "alert",
        carrying_remedy(),
    );
    let Ok(files) = contract.files() else {
        unreachable!("an event its kind describes alike is the ordinary case");
    };
    assert_eq!(
        file(&files, INDEX).pointer("/events"),
        Some(&json!({
            "heartbeat_seconds": 15,
            "kinds": {
                "alert": { "schema": "kinds/alert.json", "nature": "record", "audience": "operator" }
            }
        }))
    );
}

#[test]
fn an_event_no_kind_describes_cannot_be_written() {
    let contract = saying(holding(&[]), "alert", carrying_remedy());
    let faults = contract.files().err().unwrap_or_default();
    assert_eq!(
        only(&faults),
        "the stream says alert, and no kind describes the envelope it is said in"
    );
}

#[test]
fn an_event_its_kind_describes_otherwise_cannot_be_written() {
    let contract = saying(
        holding(&[("alert", carrying_remedy())]),
        "alert",
        json!({ "$schema": DIALECT, "type": "string" }),
    );
    let faults = contract.files().err().unwrap_or_default();
    assert_eq!(
        only(&faults),
        "the stream says alert, and no kind describes the envelope it is said in"
    );
}

#[test]
fn an_argument_reaches_a_definition_by_its_file_name_and_the_definition_is_written() {
    let contract = Contract {
        actions: lemonfiber_api::actions::published::every(|_| false),
        ..holding(&[])
    };
    let files = contract.files().unwrap_or_default();
    let undo = file(&files, "actions/undo.json");
    assert_eq!(
        undo.pointer("/arguments/0/type/anyOf/0/$ref"),
        Some(&json!("../defs/Instant.json")),
        "{undo}"
    );
    assert_eq!(
        file(&files, "defs/Instant.json").get("type"),
        Some(&json!("integer"))
    );
}

#[test]
fn what_a_member_may_not_be_shown_is_written_and_named_only_where_the_contract_carries_it() {
    let words =
        json!({ "names": ["a part"], "terms": ["a term"], "sizes": ["gb"], "examples": [] });
    let carrying = holding(&[]).with_household_words(words.clone()).files();
    let bare = holding(&[]).files();

    let carried = carrying.unwrap_or_default();
    assert_eq!(file(&carried, "household-words.json"), words);
    assert_eq!(
        file(&carried, INDEX).get("household_words"),
        Some(&json!("household-words.json"))
    );
    let bare = bare.unwrap_or_default();
    assert!(!bare.contains_key("household-words.json"));
    assert_eq!(file(&bare, INDEX).get("household_words"), None);
}
