use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use serde_json::json;

use super::listed::{listing, UPSTREAM};
use super::{engine, failed_at, json_at, posted, recorded, source, FRONTED};
use crate::ports::http::PROBLEM;

const CLAIM: &str = "conformance/owner.claim@1/claim-answers.json";

/// Jellyfin's adapter claiming it with a code an account outside the house shows.
fn coded() -> String {
    FRONTED
        .replace(
            "speaks      = [\"subtitles.fetch@1\"]",
            "speaks      = [\"subtitles.fetch@1\", \"owner.claim@1\"]\nupstream    = { code = { secret = \"claim\" } }\n",
        )
        .replace(
            "[[proof]]",
            "[[secret]]\nid            = \"claim\"\nof            = \"jellyfin\"\nwhy           = \"Claim it\"\nlapses_s      = 240\nrecorded_with = \"claim-0000\"\n\n[[proof]]",
        )
}

/// The adapter refusing the stand-in code, as the account outside refuses a lapsed one,
/// and saying nobody holds the part.
fn refusing(claim: Answer) -> Arc<Fake> {
    claiming(vec![claim])
}

/// The adapter answering the claim with each of `claims` in turn, then as [`refusing`].
fn claiming(claims: Vec<Answer>) -> Arc<Fake> {
    let json = |body: &str| Answer::served(200, "application/json", body);
    Fake::by_path_in_turn(vec![
        ("/health", vec![Answer::reply(200, "ok")]),
        (
            "/lemonfiber/adapter/v1/ready",
            vec![Answer::reply(200, "true")],
        ),
        listing(UPSTREAM, "10.11.11"),
        (
            "/System/Info/Public",
            vec![json("{\"ProductName\": \"Jellyfin Server\"}")],
        ),
        (
            "/watching",
            vec![
                Answer::served(401, "text/plain", "Unauthorized"),
                json("[]"),
            ],
        ),
        ("/watch", vec![json("null")]),
        ("/claimed_by", vec![json("null")]),
        ("/claim", claims),
        (
            "/owner",
            vec![
                Answer::served(401, "text/plain", "Unauthorized"),
                json("\"open\""),
            ],
        ),
        super::since_published(),
    ])
}

fn unavailable() -> Answer {
    Answer::served(
        503,
        PROBLEM,
        r#"{"type": "unavailable", "detail": "the account is not answering"}"#,
    )
}

fn refused() -> Answer {
    Answer::served(
        500,
        PROBLEM,
        r#"{"type": "refused", "detail": "the account refused the code"}"#,
    )
}

#[tokio::test(start_paused = true)]
async fn a_part_claimed_with_a_code_records_the_refusal_of_its_stand_in_and_goes_on_unclaimed() {
    let at = source("fronted-coded", &coded());
    let http = refusing(refused());
    let read = recorded(&at, &engine(), &http, Some(7)).await;

    assert_eq!(failed_at(&read), Vec::new());
    assert_eq!(posted(&http, "/claim").len(), 1);
    assert_eq!(
        json_at(&at, CLAIM).pointer("/response/json/type"),
        Some(&json!("refused"))
    );
    assert_eq!(
        json_at(&at, "conformance/owner.claim@1/owner-answers.json").pointer("/response/json"),
        Some(&json!("open"))
    );
}

#[tokio::test(start_paused = true)]
async fn a_part_claimed_with_a_code_is_asked_again_only_while_it_is_not_answering() {
    let at = source("fronted-coded-waiting", &coded());
    let http = claiming(vec![unavailable(), refused()]);
    let read = recorded(&at, &engine(), &http, Some(7)).await;

    assert_eq!(failed_at(&read), Vec::new());
    assert_eq!(posted(&http, "/claim").len(), 2);
    assert_eq!(
        json_at(&at, CLAIM).pointer("/response/json/type"),
        Some(&json!("refused"))
    );
}

#[tokio::test(start_paused = true)]
async fn a_part_claimed_with_a_code_that_never_answers_fails_at_its_health_limit() {
    let at = source("fronted-coded-silent", &coded());
    let http = claiming(vec![unavailable()]);
    let read = recorded(&at, &engine(), &http, Some(7)).await;

    assert_eq!(
        failed_at(&read),
        vec![(
            "claim".to_owned(),
            "it did not answer the claim within its health's limit".to_owned()
        )]
    );
    assert!(posted(&http, "/claim").len() > 1);
}

#[tokio::test(start_paused = true)]
async fn a_part_claimed_with_a_code_taken_only_once_its_upstream_restarts_fails_at_its_claim() {
    let at = source("fronted-coded-restarting", &coded());
    let http = claiming(vec![Answer::reply(205, "")]);
    let read = recorded(&at, &engine(), &http, Some(7)).await;

    assert_eq!(
        failed_at(&read),
        vec![(
            "claim".to_owned(),
            "it takes the claim only once its upstream starts again, which a recording does not do"
                .to_owned()
        )]
    );
    assert_eq!(posted(&http, "/claim").len(), 1);
}
