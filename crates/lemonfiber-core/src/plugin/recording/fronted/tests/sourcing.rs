//! An indexer source's key, at the place its contract names a credential the upstream
//! issues: written as `<redacted>` over a string that is not empty, any other value
//! written as it is, and a check holding the place to its shape and nothing more.

use std::path::Path;
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;
use serde_json::{Value, json};

use super::checking::checked;
use super::listed::{UPSTREAM, listing};
use super::{FRONTED, PROVED, engine, failed_at, json_at, recorded, source};
use crate::plugin::recording::{Recorded, Took};

const TORZNAB: &str = "conformance/indexer.source@1/torznab-answers.json";
const IDENTITY: &str = "conformance/indexer.source@1/identity-answers.json";
const REFUSES: &str = "conformance/indexer.source@1/refuses-without-the-key.json";

/// The address every answer of the source names, which no scrub reaches.
const URL: &str = "http://trackarr:3000/api/torznab";

/// What a recording of the key a source answers holds where the key is a credential.
const WRITTEN: &str = "<redacted>";

/// The plugin whose adapter speaks `indexer.source@1` in front of its upstream.
fn sourcing() -> String {
    FRONTED
        .replace(
            "speaks      = [\"subtitles.fetch@1\"]",
            "speaks      = [\"indexer.source@1\"]",
        )
        .replace(
            "provides    = [\"subtitles.fetch\"]",
            "provides    = [\"indexer.source\"]",
        )
}

/// An adapter answering `torznab` with `answered`, and `identity` with a field named as a
/// key that no contract names a credential.
fn source_answering(answered: &Value) -> Arc<Fake> {
    let json = |body: String| Answer::served(200, "application/json", body);
    Fake::by_path_in_turn(vec![
        ("/health", vec![Answer::reply(200, "ok")]),
        (
            "/lemonfiber/adapter/v1/ready",
            vec![Answer::reply(200, "true")],
        ),
        listing(UPSTREAM, "10.11.11"),
        (
            "/System/Info/Public",
            vec![json("{\"ProductName\": \"Jellyfin Server\"}".to_owned())],
        ),
        (
            "/lemonfiber/indexer.source/v1/identity",
            vec![
                Answer::served(401, "text/plain", "Unauthorized"),
                json(json!({"name": "Trackarr", "version": "1.0.0", "api_key": "abc"}).to_string()),
            ],
        ),
        (
            "/lemonfiber/indexer.source/v1/torznab",
            vec![json(answered.to_string())],
        ),
    ])
}

/// What `torznab` answers with `api_key` as its key.
fn torznab(api_key: &Value) -> Value {
    json!({"url": URL, "api_key": api_key, "categories": [2000, 5000]})
}

/// Every recording the plugin's run writes, each given a note of its author's.
fn noted(at: &Path) {
    for fixture in [PROVED, REFUSES, IDENTITY, TORZNAB] {
        let at = at.join(fixture);
        let text = std::fs::read_to_string(&at).unwrap_or_default();
        let _ = std::fs::write(
            &at,
            text.replacen("\"note\": \"\"", "\"note\": \"Why.\"", 1),
        );
    }
}

/// The plugin's recordings, taken with `torznab` answering `recorded_with`, each noted.
async fn recorded_answering(name: &str, recorded_with: &Value) -> Scratch {
    let at = source(name, &sourcing());
    let read = recorded(&at, &engine(), &source_answering(recorded_with), Some(7)).await;
    assert_eq!(failed_at(&read), Vec::new());
    noted(&at);
    at
}

/// What a check of the recordings at `at` came to for `torznab` answering `taken`.
async fn torznab_checked(at: &Path, taken: &Value) -> (Recorded, Option<Took>) {
    let read = checked(at, &engine(), &source_answering(taken), None).await;
    let took = read
        .recordings
        .iter()
        .find(|one| one.fixture.as_deref() == Some(TORZNAB))
        .map(|one| one.took.clone());
    (read, took)
}

/// Why a check refused the recording of `torznab`, where it did.
fn refused(took: Option<Took>) -> String {
    match took {
        Some(Took::Unreproduced { why }) => why,
        other => format!("not refused: {other:?}"),
    }
}

#[tokio::test]
async fn a_key_a_source_answers_is_written_redacted_however_short_and_held_to_any_key() {
    let at = recorded_answering("fronted-source-short-key", &torznab(&json!("k3y"))).await;

    assert_eq!(
        json_at(&at, TORZNAB).pointer("/response/json"),
        Some(&torznab(&json!(WRITTEN)))
    );
    assert_eq!(
        json_at(&at, IDENTITY).pointer("/response/json/api_key"),
        Some(&json!("abc")),
        "a field no contract names a credential is written as it is, whatever it is called"
    );
    let (read, took) = torznab_checked(&at, &torznab(&json!("another-key-made-afresh"))).await;

    assert_eq!(took, Some(Took::Reproduced));
    assert!(read.holds, "{read:?}");
}

#[tokio::test]
async fn a_redacted_key_is_not_held_by_a_key_of_another_type_an_empty_one_or_none() {
    let at = recorded_answering("fronted-source-unshaped", &torznab(&json!("k3y"))).await;
    let mut missing = torznab(&json!(null));
    if let Some(fields) = missing.as_object_mut() {
        fields.remove("api_key");
    }
    let taken = [
        torznab(&json!("")),
        torznab(&json!(null)),
        torznab(&json!(1234)),
        torznab(&json!(["k3y"])),
        missing,
    ];
    assert_eq!(taken.len(), 5);

    for again in &taken {
        let (read, took) = torznab_checked(&at, again).await;
        let why = refused(took);
        assert!(
            why.starts_with(&format!(
                "{TORZNAB} is not what was taken again: at /response/json/api_key "
            )),
            "{again}: {why}"
        );
        assert!(!read.holds);
    }
}

#[tokio::test]
async fn a_redacted_key_never_excuses_a_difference_anywhere_else_in_the_answer() {
    let at = recorded_answering("fronted-source-elsewhere", &torznab(&json!("k3y"))).await;
    let moved = json!({"url": "http://elsewhere:3000/api/torznab", "api_key": "k3y", "categories": [2000, 5000]});
    let fewer = json!({"url": URL, "api_key": "k3y", "categories": [2000]});
    let more = json!({"url": URL, "api_key": "k3y", "categories": [2000, 5000], "extra": true});

    let differing = [
        (moved, "/response/json/url"),
        (fewer, "/response/json/categories"),
        (more, "/response/json/extra"),
    ];
    assert_eq!(differing.len(), 3);

    for (again, place) in &differing {
        let (read, took) = torznab_checked(&at, again).await;
        let why = refused(took);
        assert!(
            why.starts_with(&format!(
                "{TORZNAB} is not what was taken again: at {place} "
            )),
            "{why}"
        );
        assert!(!read.holds);
    }
}

#[tokio::test]
async fn a_key_that_is_not_a_string_that_is_not_empty_is_written_and_compared_as_it_is() {
    let held = [json!(""), json!(null), json!(0)];
    assert_eq!(held.len(), 3);

    for (index, value) in held.iter().enumerate() {
        let at =
            recorded_answering(&format!("fronted-source-literal-{index}"), &torznab(value)).await;
        assert_eq!(
            json_at(&at, TORZNAB).pointer("/response/json"),
            Some(&torznab(value)),
            "{value}"
        );

        let (_, same) = torznab_checked(&at, &torznab(value)).await;
        assert_eq!(same, Some(Took::Reproduced), "{value}");
        let (_, keyed) = torznab_checked(&at, &torznab(&json!("k3y"))).await;
        assert!(
            refused(keyed).starts_with(&format!(
                "{TORZNAB} is not what was taken again: at /response/json/api_key "
            )),
            "{value}"
        );
    }
}

#[tokio::test]
async fn a_recording_holding_a_key_written_out_is_refused_without_saying_it() {
    let at = recorded_answering("fronted-source-written-out", &torznab(&json!("k3y"))).await;
    let recording = at.join(TORZNAB);
    let text = std::fs::read_to_string(&recording).unwrap_or_default();
    let literal = ["k3y", "written", "out"].join("-");
    let held = text.replacen(WRITTEN, &literal, 1);
    assert_ne!(held, text);
    let _ = std::fs::write(&recording, &held);

    let (read, took) = torznab_checked(&at, &torznab(&Value::String(literal.clone()))).await;
    let why = refused(took);

    assert!(!read.holds);
    assert!(
        why.starts_with(&format!(
            "{TORZNAB} is not what was taken again: at /response/json/api_key it holds a \
             credential its contract names written out, where a recording holds {WRITTEN}"
        )),
        "the refusal names the place"
    );
    assert!(!why.contains(&literal), "the refusal does not say the key");
}
