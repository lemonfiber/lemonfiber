//! What the contract the fronting adapter speaks holds: the cases a run asks, where it
//! writes them, and the answer of an adapter built before an operation was added.

use lemonfiber_fixtures::http::Answer;
use serde_json::Value;

use super::super::speaking::contracts;
use super::{answering, engine, posted, recorded, source, FRONTED, PROVED};

/// The path every operation of the contract the adapter speaks is posted beneath.
const SPOKEN: &str = "/lemonfiber/subtitles.fetch/v1/";

/// The adapter answering each operation its contract gained after the major was first
/// published as an adapter built before then answers it.
pub(super) fn since_published() -> (&'static str, Vec<Answer>) {
    (
        SPOKEN,
        vec![Answer::served(
            500,
            crate::ports::http::PROBLEM,
            r#"{"type": "unsupported", "detail": "it was built before this operation"}"#,
        )],
    )
}

/// Each case of the contract the adapter speaks, in the order a run asks them.
pub(super) fn cases() -> Vec<String> {
    lemonfiber_contract::conformance::cases(
        &lemonfiber_contract::capabilities::subtitles::fetch::capability(),
    )
    .into_iter()
    .map(|case| case.case)
    .collect()
}

/// Where a run writes each recording: the proof's, then each case's in turn.
pub(super) fn written() -> Vec<String> {
    std::iter::once(PROVED.to_owned())
        .chain(
            cases()
                .iter()
                .map(|case| format!("conformance/subtitles.fetch@1/{case}.json")),
        )
        .collect()
}

#[tokio::test]
async fn each_case_is_asked_within_its_operations_deadline() {
    let at = source("fronted-deadline", FRONTED);
    let http = answering();
    recorded(&at, &engine(), &http, Some(7)).await;
    let asked: Vec<(String, Option<std::time::Duration>)> = posted(&http, "")
        .into_iter()
        .filter_map(|request| {
            let operation = request.url.split(SPOKEN).nth(1)?.to_owned();
            Some((operation, request.deadline))
        })
        .collect();
    let declared: Vec<(String, Option<std::time::Duration>)> =
        lemonfiber_contract::conformance::cases(
            &lemonfiber_contract::capabilities::subtitles::fetch::capability(),
        )
        .into_iter()
        .map(|case| {
            (
                case.operation.name.to_owned(),
                Some(case.operation.bounds.deadline),
            )
        })
        .collect();
    assert_eq!(asked.len(), cases().len());
    assert_eq!(asked, declared);
}

/// What the case registering a download client posts to the adapter of [`FRONTED`] when
/// it speaks `spoken`.
fn registering(spoken: &str) -> Option<Value> {
    let manifest = lemonfiber_plugin::Manifest::from_toml(
        &FRONTED
            .replace("\"subtitles.fetch@1\"", &format!("\"{spoken}\""))
            .replace("\"subtitles.fetch\"", "\"library.curate\""),
    );
    assert!(manifest.is_ok(), "{manifest:?}");
    let manifest = manifest.ok()?;
    let adapter = manifest
        .services
        .iter()
        .find(|service| !service.speaks.is_empty())?;
    contracts(adapter).into_iter().find_map(|(_, capability)| {
        capability
            .operations
            .into_iter()
            .find(|operation| operation.name == "register_download_client")
            .map(|operation| operation.asks)
    })
}

#[test]
fn a_curator_is_posted_the_completed_folder_from_the_minor_that_added_it() {
    let below = registering("library.curate@1.9");
    let at = registering("library.curate@1.10");

    assert!(
        below
            .as_ref()
            .is_some_and(|asks| asks.pointer("/client/category").is_some()
                && asks.pointer("/client/completed").is_none()),
        "{below:?}"
    );
    assert!(
        at.as_ref()
            .and_then(|asks| asks.pointer("/client/completed"))
            .is_some_and(Value::is_string),
        "{at:?}"
    );
}
