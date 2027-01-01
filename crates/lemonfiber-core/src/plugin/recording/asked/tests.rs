use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_plugin::{Manifest, Request};

use super::super::scrubbed::{REDACTED, Scrub};
use super::super::tests::asking::{SERVED, operated};
use super::{ANSWERED_WITHIN, Item, answered, items, kept, unrecorded};
use crate::ports::http::{Response, Unreachable};

const PROVED: &str = r#"
[[proof]]
id      = "sonarr.answers"
title   = "It answers"
request = { method = "GET", path = "/api/v3/system/status", accept = "application/json" }
expect  = { status = 401, json_is_absent = true }
fixture = "recordings/sonarr/status.json"
why     = "It is there."

[[contribution]]
at       = "doctor.check"
id       = "sonarr:answers"
title    = "Sonarr answers"
category = "connectivity"
request  = { method = "GET", path = "/ping" }
expect   = { status = 200 }
fixture  = "recordings/sonarr/ping.json"
why      = "It is there."

[[contribution]]
at     = "doctor.remedy"
id     = "sonarr:restart"
for    = "sonarr:answers"
action = "Restart Sonarr"
why    = "It stopped."
"#;

#[test]
fn every_request_recording_is_named_in_order_and_only_an_operators_probe_is_keyed() {
    let text = format!("{}{PROVED}", operated());
    let Ok(manifest) = Manifest::from_toml(&text) else {
        return;
    };
    let named: Vec<(String, Option<String>, Option<&str>, bool)> = items(&manifest)
        .into_iter()
        .map(|item| (item.named, item.service, item.fixture, item.keyed))
        .collect();
    let sonarr = Some("sonarr".to_owned());
    assert_eq!(
        named,
        vec![
            (
                "proof sonarr.answers".to_owned(),
                sonarr.clone(),
                Some("recordings/sonarr/status.json"),
                false
            ),
            (
                "claim library.curate probe guarded".to_owned(),
                sonarr.clone(),
                Some("recordings/sonarr/library-curate-guarded.json"),
                false
            ),
            (
                "claim library.curate probe wanted".to_owned(),
                sonarr.clone(),
                Some("recordings/sonarr/library-curate-wanted.json"),
                true
            ),
            (
                "check sonarr:answers".to_owned(),
                sonarr,
                Some("recordings/sonarr/ping.json"),
                false
            ),
        ]
    );
}

#[test]
fn a_claim_probe_asking_nothing_of_the_service_is_no_request_recording() {
    let text = format!("{}{PROVED}", operated());
    let Ok(mut manifest) = Manifest::from_toml(&text) else {
        return;
    };
    for claim in &mut manifest.claims {
        for probe in claim
            .probes
            .iter_mut()
            .filter(|probe| probe.id == "guarded")
        {
            probe.request = None;
        }
    }

    let named: Vec<String> = items(&manifest)
        .into_iter()
        .map(|item| item.named)
        .collect();

    assert_eq!(
        named,
        vec![
            "proof sonarr.answers".to_owned(),
            "claim library.curate probe wanted".to_owned(),
            "check sonarr:answers".to_owned(),
        ]
    );
}

#[tokio::test]
async fn what_the_request_accepts_is_sent_and_no_credential_beside_it() {
    let http = Fake::always(Answer::reply(200, "{}"));
    let asked = request("/api/v3/system/status", Some("application/json"));

    let _ = answered(http.as_ref(), 8, &item(&asked, false), &unscrubbed()).await;

    let sent: Vec<(String, Vec<(String, String)>)> = http
        .requests()
        .into_iter()
        .map(|one| (one.url, one.headers))
        .collect();
    let one = (
        "http://127.0.0.1:8/api/v3/system/status".to_owned(),
        vec![("Accept".to_owned(), "application/json".to_owned())],
    );
    assert_eq!(sent, vec![one.clone(), one]);
}

#[tokio::test]
async fn each_header_a_proof_names_is_sent_after_what_it_accepts() {
    let http = Fake::always(Answer::reply(403, "{}"));
    let asked = Request {
        headers: [(
            "Target-URL".to_owned(),
            "http://sonarr:8989/ping".to_owned(),
        )]
        .into(),
        ..request("/cors-proxy", Some("application/json"))
    };

    let _ = answered(http.as_ref(), 8, &item(&asked, false), &unscrubbed()).await;

    assert_eq!(
        http.request().map(|one| one.headers),
        Some(vec![
            ("Accept".to_owned(), "application/json".to_owned()),
            (
                "Target-URL".to_owned(),
                "http://sonarr:8989/ping".to_owned()
            ),
        ])
    );
}

fn unscrubbed() -> Scrub {
    Scrub::of(&[], None)
}

fn item(request: &Request, keyed: bool) -> Item<'_> {
    Item {
        named: "proof p".to_owned(),
        service: Some("s".to_owned()),
        request,
        fixture: Some("f.json"),
        keyed,
    }
}

fn request(path: &str, accept: Option<&str>) -> Request {
    Request {
        method: "GET".to_owned(),
        path: path.to_owned(),
        accept: accept.map(str::to_owned),
        varies: std::collections::BTreeMap::new(),
        headers: std::collections::BTreeMap::new(),
    }
}

#[tokio::test]
async fn a_request_lemonfiber_cannot_send_as_declared_is_refused_and_never_sent() {
    let http = Fake::always(Answer::reply(200, "{}"));
    let odd = Request {
        method: "BREW".to_owned(),
        ..request("/x", None)
    };
    assert!(
        answered(http.as_ref(), 8, &item(&odd, false), &unscrubbed())
            .await
            .is_err_and(|why| why.contains("BREW"))
    );
    let elsewhere = request("@elsewhere.example/x", None);
    assert!(
        answered(http.as_ref(), 8, &item(&elsewhere, false), &unscrubbed())
            .await
            .is_err_and(|why| why.contains("not a route"))
    );
    assert!(http.requests().is_empty());
}

#[test]
fn an_answer_is_kept_as_its_status_its_content_type_and_its_parsed_body_or_its_beginning() {
    let json = kept(&Response {
        status: 200,
        headers: vec![
            ("Content-Type".to_owned(), "application/json".to_owned()),
            ("Set-Cookie".to_owned(), "session=1".to_owned()),
        ],
        body: "{\"a\": 1}".to_owned(),
    });
    assert_eq!(json.status, 200);
    assert_eq!(
        json.headers.into_iter().collect::<Vec<_>>(),
        vec![("content-type".to_owned(), "application/json".to_owned())]
    );
    assert_eq!(json.json, Some(serde_json::json!({"a": 1})));
    assert_eq!(json.body_starts_with, None);
    let text = kept(&Response {
        status: 401,
        headers: Vec::new(),
        body: format!("{}é{}", "a".repeat(1023), "b".repeat(10)),
    });
    assert!(text.headers.is_empty());
    assert_eq!(text.json, None);
    assert_eq!(text.body_starts_with, Some("a".repeat(1023)));
    let empty = kept(&Response {
        status: 401,
        headers: Vec::new(),
        body: String::new(),
    });
    assert_eq!((empty.json, empty.body_starts_with), (None, None));
    let null = kept(&Response {
        status: 200,
        headers: Vec::new(),
        body: "null".to_owned(),
    });
    assert_eq!(
        (null.json, null.body_starts_with.as_deref()),
        (None, Some("null"))
    );
}

const CHECKED: &str = r#"
[[contribution]]
at       = "doctor.check"
id       = "sonarr:answers"
title    = "Sonarr answers"
category = "credentials"
request  = { method = "GET", path = "/api/v3/system/status" }
expect   = { status = 401 }
fixture  = "recordings/sonarr/checked.json"
why      = "It is there."
"#;

#[test]
fn a_contributed_check_asking_a_request_is_recorded_from_the_service_it_settles() {
    let text = format!("{SERVED}{CHECKED}");
    let manifest = Manifest::from_toml(&text);
    assert!(manifest.is_ok(), "{manifest:?}");
    let Ok(manifest) = manifest else {
        return;
    };
    assert!(
        items(&manifest)
            .iter()
            .any(|item| item.named == "check sonarr:answers"
                && item.service.as_deref() == Some("sonarr")
                && item.fixture == Some("recordings/sonarr/checked.json")
                && !item.keyed)
    );
}

#[test]
fn a_request_with_nowhere_to_write_or_no_service_to_ask_is_said_why() {
    let asked = request("/x", None);
    let unfixtured = Item {
        fixture: None,
        ..item(&asked, false)
    };
    assert!(unrecorded(&unfixtured).contains("names no fixture"));
    let unsettled = Item {
        service: None,
        ..item(&asked, false)
    };
    assert!(unrecorded(&unsettled).contains("does not settle"));
}

#[tokio::test(start_paused = true)]
async fn a_service_that_never_answers_a_request_fails_it_at_its_limit() {
    let asked = request("/x", None);
    let said = answered(
        Fake::silent().as_ref(),
        8,
        &item(&asked, false),
        &unscrubbed(),
    )
    .await;
    assert!(
        said.as_ref()
            .is_err_and(|why| why.contains("did not answer within 30 seconds")),
        "{said:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_service_that_answers_once_and_never_again_fails_the_request_at_its_limit() {
    let http = Fake::in_turn(vec![Answer::reply(200, r#"{"version":"1.43.4"}"#)]);
    let asked = request("/identity", None);

    let said = answered(http.as_ref(), 8, &item(&asked, false), &unscrubbed()).await;

    assert!(
        said.as_ref()
            .is_err_and(|why| why.contains("it answered once and not again within 30 seconds")),
        "{said:?}"
    );
}

/// A list of settings holding `count` settings, each with its declared choices.
fn settings(count: usize) -> String {
    let each: Vec<serde_json::Value> = (0..count)
        .map(|at| serde_json::json!({ "id": format!("S{at}"), "enumValues": "0:Public" }))
        .collect();
    serde_json::json!({ "MediaContainer": { "Setting": each } }).to_string()
}

fn varying(path: &str, varies: &[(&str, &str)]) -> Request {
    Request {
        varies: varies
            .iter()
            .map(|(place, shape)| ((*place).to_owned(), (*shape).to_owned()))
            .collect(),
        ..request(path, None)
    }
}

#[tokio::test(start_paused = true)]
async fn an_answer_that_changes_once_and_then_holds_is_kept_as_it_settled() {
    let http = Fake::in_turn(vec![
        Answer::reply(200, settings(2)),
        Answer::reply(200, settings(3)),
        Answer::reply(200, settings(3)),
    ]);
    let asked = varying(
        "/:/prefs",
        &[("/MediaContainer/Setting/2/enumValues", "^[0-9]+:[A-Za-z]+$")],
    );

    let kept = answered(http.as_ref(), 8, &item(&asked, false), &unscrubbed()).await;

    assert_eq!(
        kept.map(|answer| answer.json),
        Ok(serde_json::from_str(&settings(3)).ok())
    );
    assert_eq!(http.requests().len(), 3);
}

#[tokio::test(start_paused = true)]
async fn a_request_declaring_no_varying_place_settles_on_two_identical_answers() {
    let http = Fake::always(Answer::reply(200, r#"{"version":"1.43.4"}"#));
    let asked = request("/identity", None);

    let kept = answered(http.as_ref(), 8, &item(&asked, false), &unscrubbed()).await;

    assert_eq!(
        kept.map(|answer| answer.json),
        Ok(Some(serde_json::json!({ "version": "1.43.4" })))
    );
    assert_eq!(http.requests().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_declared_place_moving_within_its_shape_does_not_keep_an_answer_from_settling() {
    let http = Fake::in_turn(vec![
        Answer::reply(200, r#"{"at":"one"}"#),
        Answer::reply(200, r#"{"at":"two"}"#),
    ]);
    let asked = varying("/x", &[("/at", "^[a-z]+$")]);

    let kept = answered(http.as_ref(), 8, &item(&asked, false), &unscrubbed()).await;

    assert_eq!(
        kept.map(|answer| answer.json),
        Ok(Some(serde_json::json!({ "at": "two" })))
    );
}

/// A service answering a count that grows on every ask, beside `beside`.
fn counting(beside: &'static str) -> std::sync::Arc<Fake> {
    let asks = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    Fake::handing(move |_| {
        let at = asks.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let body = serde_json::json!({ "count": format!("{beside}{at}") }).to_string();
        Box::pin(async move {
            Ok::<_, Unreachable>(Response {
                status: 200,
                headers: Vec::new(),
                body,
            })
        })
    })
}

#[tokio::test(start_paused = true)]
async fn an_answer_that_never_settles_is_refused_at_the_existing_limit_naming_what_kept_changing() {
    let http = counting("n");
    let asked = request("/x", None);
    let started = tokio::time::Instant::now();

    let said = answered(http.as_ref(), 8, &item(&asked, false), &unscrubbed()).await;

    assert_eq!(started.elapsed(), ANSWERED_WITHIN);
    let asks = http.requests().len();
    assert_eq!(
        said.err(),
        Some(format!(
            "its answers did not settle within 30 seconds: at /response/json/count one answer \
             holds \"n{}\" where the next holds \"n{}\"",
            asks.saturating_sub(2),
            asks.saturating_sub(1)
        ))
    );
}

#[tokio::test(start_paused = true)]
async fn a_place_that_kept_changing_shows_no_credential_the_run_made() {
    const MADE: &str = "f0e1d2c3b4a5968778695a4b3c2d1e0f";
    let http = counting(MADE);
    let asked = request("/x", None);

    let said = answered(
        http.as_ref(),
        8,
        &item(&asked, false),
        &Scrub::of(&[MADE.to_owned()], None),
    )
    .await;

    assert!(
        said.as_ref()
            .is_err_and(|why| !why.contains(MADE)
                && why.contains(&format!("one answer holds \"{REDACTED}"))),
        "{said:?}"
    );
}
