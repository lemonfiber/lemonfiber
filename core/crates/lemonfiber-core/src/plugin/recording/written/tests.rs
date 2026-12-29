use std::collections::BTreeMap;

use serde_json::{json, Value};

use super::{checked, unsettled, Varying, ANSWERED_AGAIN};
use crate::plugin::recorded::{Answer, Asked, Of, Recording};
use crate::plugin::recording::Took;

/// Where a Plex server says which server it is.
const PLACE: &str = "/MediaContainer/machineIdentifier";

/// Where a health answer holds its database's latency.
const LATENCY: &str = "/checks/postgres/latency";

/// The identity a Plex server answered on one run.
const FIRST: &str = "946d83ffdbc9067a9ff34de253bff49bec92708f";

/// The identity it answered on another.
const SECOND: &str = "0b7d4c2a8e6f1b3d5a7c9e0f2b4d6a8c5f3c9a1e";

/// A recording of `/identity` answering `json`.
fn identity(json: Value) -> Recording {
    answered_with(200, json)
}

/// A recording of `/identity` answering `json` with `status`.
fn answered_with(status: u16, json: Value) -> Recording {
    Recording {
        recorded_from: "docker.io/plexinc/pms-docker@sha256:e0ab".to_owned(),
        note: "A fresh server.".to_owned(),
        of: Of::Request {
            request: Asked {
                method: "GET".to_owned(),
                path: "/identity".to_owned(),
                accept: Some("application/json".to_owned()),
                headers: std::collections::BTreeMap::new(),
            },
            response: Answer {
                status,
                json: Some(json),
                ..Answer::default()
            },
        },
    }
}

/// What holding a recording answering `held` to one answering `taken` comes to, with
/// `varies` declared.
fn held_to(held: &Value, taken: Value, varies: &[(&str, &str)]) -> Took {
    let varies: BTreeMap<String, String> = varies
        .iter()
        .map(|(place, shape)| ((*place).to_owned(), (*shape).to_owned()))
        .collect();
    let written = crate::plugin::rendered(&identity(held.clone())).unwrap_or_default();
    checked(
        "identity.json",
        Some(&written),
        &identity(taken),
        false,
        Varying::declared(&varies),
    )
}

/// The answer a Plex server gives with `identifier` at [`PLACE`] and `version` beside it.
fn answering(identifier: &str, version: &str) -> Value {
    json!({ "MediaContainer": { "machineIdentifier": identifier, "version": version } })
}

#[test]
fn a_declared_place_varies_within_its_shape_and_is_taken_again() {
    let took = held_to(
        &answering(FIRST, "1.43.4"),
        answering(SECOND, "1.43.4"),
        &[(PLACE, "[0-9a-f]{40}")],
    );
    assert_eq!(took, Took::Reproduced);
}

/// A health answer holding how long its database took to answer, in milliseconds.
fn latency(milliseconds: &Value) -> Value {
    json!({ "checks": { "postgres": { "status": "up", "latency": milliseconds } } })
}

#[test]
fn a_declared_place_holding_a_number_is_held_by_its_json_text() {
    let declared = [(LATENCY, "^[0-9]+$")];
    assert_eq!(
        held_to(&latency(&json!(1)), latency(&json!(2)), &declared),
        Took::Reproduced
    );
    for taken in [json!(1.5), json!(true), json!(null)] {
        let took = held_to(&latency(&json!(1)), latency(&taken), &declared);
        assert!(
            matches!(took, Took::Unreproduced { .. }),
            "{taken}: {took:?}"
        );
    }
    let varies: BTreeMap<String, String> = [(LATENCY.to_owned(), "^[0-9]+$".to_owned())].into();
    assert_eq!(
        unsettled(
            &gave(200, latency(&json!(1))),
            &gave(200, latency(&json!(2))),
            Varying::declared(&varies),
        ),
        None
    );
}

#[test]
fn the_same_kind_of_value_at_a_place_nobody_declared_still_has_to_match() {
    let took = held_to(
        &answering(FIRST, FIRST),
        answering(SECOND, SECOND),
        &[(PLACE, "[0-9a-f]{40}")],
    );
    assert!(matches!(took, Took::Unreproduced { .. }), "{took:?}");
    let undeclared = held_to(
        &answering(FIRST, "1.43.4"),
        answering(SECOND, "1.43.4"),
        &[],
    );
    assert!(
        matches!(undeclared, Took::Unreproduced { .. }),
        "{undeclared:?}"
    );
}

#[test]
fn a_value_out_of_its_shape_or_missing_at_a_declared_place_is_not_taken_again() {
    for taken in [
        answering("946d83ff", "1.43.4"),
        answering(&format!("{FIRST}0"), "1.43.4"),
        json!({ "MediaContainer": { "version": "1.43.4" } }),
    ] {
        let took = held_to(
            &answering(FIRST, "1.43.4"),
            taken.clone(),
            &[(PLACE, "[0-9a-f]{40}")],
        );
        assert!(
            matches!(took, Took::Unreproduced { .. }),
            "{taken}: {took:?}"
        );
    }
}

/// What holding a recording answering `held` with `status` to one answering `taken` comes
/// to, where what is answered is a household and each member's last sighting an instant.
fn household_held_to(status: u16, held: &Value, taken: Value) -> Took {
    let household = lemonfiber_contract::capabilities::all()
        .into_iter()
        .flat_map(|capability| capability.operations)
        .find(|operation| {
            operation.capability == "identity.source" && operation.name == "household"
        })
        .map(|operation| operation.answered.as_value().clone())
        .unwrap_or_default();
    let written = crate::plugin::rendered(&answered_with(status, held.clone())).unwrap_or_default();
    checked(
        "household.json",
        Some(&written),
        &answered_with(status, taken),
        false,
        Varying::answered(&household, &[]),
    )
}

/// A household of one member, last seen at `last_seen`.
fn seen_at(last_seen: &Value) -> Value {
    json!([{
        "id": "<redacted>",
        "name": "admin",
        "claimed": true,
        "last_seen": last_seen,
        "access": {"administrator": true, "disabled": false, "every_library": true, "libraries": [], "unrated": "let-through", "age_limit": null},
    }])
}

#[test]
fn an_instant_the_answer_types_differs_on_every_run_and_is_taken_again() {
    let took = household_held_to(
        200,
        &seen_at(&json!(1_790_000_000)),
        seen_at(&json!(1_790_000_042)),
    );
    assert_eq!(took, Took::Reproduced);
}

#[test]
fn an_instant_out_of_its_shape_or_in_a_refusal_has_to_match() {
    for taken in [
        seen_at(&json!("1790000042")),
        seen_at(&json!(-1)),
        seen_at(&Value::Null),
    ] {
        let took = household_held_to(200, &seen_at(&json!(1_790_000_000)), taken.clone());
        assert!(
            matches!(took, Took::Unreproduced { .. }),
            "{taken}: {took:?}"
        );
    }
    let refused = household_held_to(
        500,
        &seen_at(&json!(1_790_000_000)),
        seen_at(&json!(1_790_000_042)),
    );
    assert!(matches!(refused, Took::Unreproduced { .. }), "{refused:?}");
}

#[test]
fn a_number_the_answer_does_not_type_an_instant_has_to_match() {
    let took = household_held_to(
        200,
        &json!([{"id": "1", "name": "admin", "claimed": true, "last_seen": null, "count": 1}]),
        json!([{"id": "1", "name": "admin", "claimed": true, "last_seen": null, "count": 2}]),
    );
    assert!(matches!(took, Took::Unreproduced { .. }), "{took:?}");
}

/// Why holding `took` was refused, or nothing where it was not.
fn why(took: Took) -> String {
    match took {
        Took::Unreproduced { why } => why,
        other => format!("{other:?}"),
    }
}

/// Where holding `took` was refused, without what the answer taken again is.
fn parting(took: Took) -> String {
    let why = why(took);
    why.split_once(&format!("; {ANSWERED_AGAIN}"))
        .map_or_else(|| why.clone(), |(parting, _)| parting.to_owned())
}

/// A recording of `/identity` answering `status` with `content_type`, and `json` or, where
/// there is none, a body beginning `text`.
fn typed(status: u16, content_type: &str, json: Option<Value>, text: &str) -> Recording {
    let mut recording = answered_with(status, Value::Null);
    if let Of::Request { response, .. } = &mut recording.of {
        response
            .headers
            .insert("content-type".to_owned(), content_type.to_owned());
        response.body_starts_with = json.is_none().then(|| text.to_owned());
        response.json = json;
    }
    recording
}

/// Why holding a recording answering 200 `[]` to `taken` was refused.
fn refused_by(taken: &Recording) -> String {
    let held = crate::plugin::rendered(&identity(json!([]))).unwrap_or_default();
    why(checked(
        "identity.json",
        Some(&held),
        taken,
        false,
        Varying::declared(&BTreeMap::new()),
    ))
}

#[test]
fn a_refusal_says_the_status_content_type_and_body_of_the_answer_taken_again() {
    let problem = json!({ "type": "about:blank", "title": "Bad Gateway", "status": 502 });
    let said = refused_by(&typed(502, "application/problem+json", Some(problem), ""));
    assert!(
        said.ends_with(
            "; the answer taken again is 502 \"application/problem+json\": \
             {\"status\":502,\"title\":\"Bad Gateway\",\"type\":\"about:blank\"}"
        ),
        "{said}"
    );
    let said = refused_by(&typed(
        500,
        "text/html",
        None,
        "<h1>Upstream unreachable</h1>",
    ));
    assert!(
        said.ends_with(
            "; the answer taken again is 500 \"text/html\": \"<h1>Upstream unreachable</h1>\""
        ),
        "{said}"
    );
}

#[test]
fn the_answer_taken_again_shows_no_credential() {
    let token = "Zq81-taken-token-value";
    let said = refused_by(&typed(
        401,
        "application/json",
        Some(json!({ "MediaContainer": { "PlexOnlineToken": token } })),
        "",
    ));
    assert!(!said.contains(token), "{said}");
    assert!(
        said.ends_with(": {\"MediaContainer\":\"(set, not shown)\"}"),
        "{said}"
    );
}

#[test]
fn a_refusal_names_the_first_place_the_recording_parts_and_both_values() {
    assert_eq!(
        parting(held_to(
            &answering(FIRST, "1.43.4"),
            answering(SECOND, "1.43.5"),
            &[(PLACE, "[0-9a-f]{40}")],
        )),
        "identity.json is not what was taken again: at /response/json/MediaContainer/version \
         it holds \"1.43.4\" where the answer taken again holds \"1.43.5\""
    );
    assert_eq!(
        parting(held_to(
            &answering(FIRST, "1.43.4"),
            json!({ "MediaContainer": { "machineIdentifier": FIRST } }),
            &[],
        )),
        "identity.json is not what was taken again: at /response/json/MediaContainer/version \
         it holds \"1.43.4\" where the answer taken again holds nothing"
    );
    let long = "x".repeat(300);
    let said = why(held_to(
        &answering(FIRST, &long),
        answering(FIRST, "1.43.4"),
        &[],
    ));
    assert!(
        said.contains(&format!("it holds \"{}…", "x".repeat(239))),
        "{said}"
    );
}

#[test]
fn a_place_out_of_its_declared_shape_is_named_with_both_values() {
    assert_eq!(
        parting(held_to(
            &answering(FIRST, "1.43.4"),
            answering("946d83ff", "1.43.4"),
            &[(PLACE, "[0-9a-f]{40}")],
        )),
        "identity.json is not what was taken again: at \
         /response/json/MediaContainer/machineIdentifier, which its request declares varying \
         as [0-9a-f]{40}, it holds \"946d83ffdbc9067a9ff34de253bff49bec92708f\" where the \
         answer taken again holds \"946d83ff\""
    );
    assert_eq!(
        parting(held_to(
            &answering(FIRST, "1.43.4"),
            json!({ "MediaContainer": { "version": "1.43.4" } }),
            &[(PLACE, "[0-9a-f]{40}")],
        )),
        "identity.json is not what was taken again: at \
         /response/json/MediaContainer/machineIdentifier, which its request declares varying \
         as [0-9a-f]{40}, it holds \"946d83ffdbc9067a9ff34de253bff49bec92708f\" where the \
         answer taken again holds nothing"
    );
}

#[test]
fn a_refusal_says_where_no_place_can_be_named() {
    assert_eq!(
        parting(household_held_to(
            200,
            &seen_at(&json!(1_790_000_000)),
            seen_at(&Value::Null),
        )),
        "household.json is not what was taken again: the answer taken again holds its \
         instants at other places"
    );
    assert_eq!(
        parting(checked(
            "identity.json",
            Some("not a recording"),
            &identity(answering(FIRST, "1.43.4")),
            false,
            Varying::declared(&BTreeMap::new()),
        )),
        "identity.json is not what was taken again: it is not JSON"
    );
}

#[test]
fn a_refusal_shows_no_credential_the_recording_or_the_answer_holds() {
    let token = "Zq81-held-token-value";
    let other = "Ys72-taken-token-value";
    let said = parting(held_to(
        &json!({ "MediaContainer": { "PlexOnlineToken": token } }),
        json!({ "MediaContainer": { "PlexOnlineToken": other } }),
        &[],
    ));
    assert_eq!(
        said,
        "identity.json is not what was taken again: at \
         /response/json/MediaContainer/PlexOnlineToken it holds (set, not shown) where the \
         answer taken again holds (set, not shown)"
    );
    let said = parting(held_to(
        &json!({ "Setting": [{ "id": "PlexOnlineToken", "value": token, "hidden": true }] }),
        json!({ "Setting": [{ "id": "PlexOnlineToken", "value": other, "hidden": true }] }),
        &[],
    ));
    assert_eq!(
        said,
        "identity.json is not what was taken again: at /response/json/Setting/0/value it \
         holds (set, not shown) where the answer taken again holds (set, not shown)"
    );
    let said = why(held_to(
        &json!({ "Setting": [{ "id": "PlexOnlineToken", "value": token }] }),
        json!({ "Setting": [] }),
        &[],
    ));
    assert!(
        said.contains("it holds [\"(set, not shown)\"] where"),
        "{said}"
    );
    let said = why(held_to(
        &json!({ "fields": [{ "name": "apiKey", "value": token }], "user": { "password": token } }),
        json!({ "fields": [] }),
        &[],
    ));
    assert!(
        said.contains("it holds [\"(set, not shown)\"] where"),
        "{said}"
    );
    for credential in [token, other] {
        assert!(!said.contains(credential), "{said}");
    }
    let said = why(held_to(
        &json!({ "user": { "password": token }, "url": format!("https://ana:{other}@example.com/") }),
        json!({ "user": { "password": other } }),
        &[],
    ));
    for credential in [token, other] {
        assert!(!said.contains(credential), "{said}");
    }
}

#[test]
fn a_place_declared_varying_shows_no_credential_out_of_its_shape() {
    let token = "Zq81-held-token-value";
    let other = "Ys72-taken token value";
    let said = parting(held_to(
        &json!({ "MediaContainer": { "PlexOnlineToken": token } }),
        json!({ "MediaContainer": { "PlexOnlineToken": other } }),
        &[("/MediaContainer/PlexOnlineToken", "[A-Za-z0-9-]+")],
    ));
    assert_eq!(
        said,
        "identity.json is not what was taken again: at \
         /response/json/MediaContainer/PlexOnlineToken, which its request declares varying as \
         [A-Za-z0-9-]+, it holds (set, not shown) where the answer taken again holds (set, not \
         shown)"
    );
    let said = why(held_to(
        &json!({ "Setting": [{ "id": "PlexOnlineToken", "value": token }] }),
        json!({ "Setting": [{ "id": "PlexOnlineToken", "value": other }] }),
        &[("/Setting/0/value", "[A-Za-z0-9-]+")],
    ));
    for credential in [token, other] {
        assert!(!said.contains(credential), "{said}");
    }
    assert!(said.contains("(set, not shown)"), "{said}");
}

#[test]
fn a_refusal_shows_nothing_a_terminal_obeys() {
    let said = why(held_to(
        &answering(FIRST, "1.43.4\u{9b}2J"),
        answering(FIRST, "1.43.4"),
        &[],
    ));
    assert!(!said.contains('\u{9b}'), "{said}");
    assert!(said.contains("it holds \"1.43.42J\""), "{said}");
}

/// The answer `/identity` gave with `status` and `json`.
fn gave(status: u16, json: Value) -> Answer {
    Answer {
        status,
        json: Some(json),
        ..Answer::default()
    }
}

#[test]
fn an_answer_alike_the_one_before_it_has_settled() {
    let varies: BTreeMap<String, String> = [(PLACE.to_owned(), "[0-9a-f]{40}".to_owned())].into();
    assert_eq!(
        unsettled(
            &gave(200, answering(FIRST, "1.43.4")),
            &gave(200, answering(SECOND, "1.43.4")),
            Varying::declared(&varies),
        ),
        None
    );
}

#[test]
fn an_answer_parting_from_the_one_before_it_is_named_where_it_parts() {
    let none = BTreeMap::new();
    assert_eq!(
        unsettled(
            &gave(503, answering(FIRST, "1.43.4")),
            &gave(200, answering(FIRST, "1.43.4")),
            Varying::declared(&none),
        ),
        Some("at /response/status one answer holds 503 where the next holds 200".to_owned())
    );
    assert_eq!(
        unsettled(
            &gave(200, answering(FIRST, "1.43.4")),
            &gave(200, answering(SECOND, "1.43.4")),
            Varying::declared(&none),
        ),
        Some(format!(
            "at /response/json/MediaContainer/machineIdentifier one answer holds \"{FIRST}\" \
             where the next holds \"{SECOND}\""
        ))
    );
}

#[test]
fn an_answer_out_of_a_declared_shape_has_not_settled() {
    let varies: BTreeMap<String, String> = [(
        "/Setting/1/enumValues".to_owned(),
        "^[0-9]+:[A-Za-z]+$".to_owned(),
    )]
    .into();
    let short = json!({ "Setting": [{ "id": "A" }] });
    let whole = json!({ "Setting": [{ "id": "A" }, { "id": "B", "enumValues": "0:Public" }] });
    assert_eq!(
        unsettled(
            &gave(200, short),
            &gave(200, whole.clone()),
            Varying::declared(&varies)
        ),
        Some(
            "at /response/json/Setting/1/enumValues, which its request declares varying as \
             ^[0-9]+:[A-Za-z]+$, one answer holds nothing where the next holds \"0:Public\""
                .to_owned()
        )
    );
    assert_eq!(
        unsettled(
            &gave(200, whole.clone()),
            &gave(200, whole),
            Varying::declared(&varies)
        ),
        None
    );
}
