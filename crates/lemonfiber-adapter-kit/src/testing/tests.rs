use axum::http::StatusCode;

use super::{answered, answers_under_its_key_alone, asked, request, KEY};
use crate::tests::{about, statement};
use crate::Kit;

fn router() -> axum::Router {
    Kit::new(KEY, statement()).router()
}

#[tokio::test]
async fn a_kit_served_under_the_key_answers_under_it_alone() {
    answers_under_its_key_alone(router, &about()).await;
}

#[tokio::test]
#[should_panic(expected = "what it is, under the plugin's key")]
async fn a_kit_served_under_another_key_is_caught() {
    answers_under_its_key_alone(|| Kit::new("another", statement()).router(), &about()).await;
}

#[tokio::test]
#[should_panic(expected = "what it says it is")]
async fn a_kit_saying_it_is_something_else_is_caught() {
    let elsewhere = lemonfiber_contract::adapter::About {
        upstream: "something else".to_owned(),
        ..about()
    };
    answers_under_its_key_alone(router, &elsewhere).await;
}

#[tokio::test]
async fn a_request_carries_its_key_and_its_answer_is_read_whole() {
    let (status, body) = asked(
        router(),
        "GET",
        "/lemonfiber/adapter/v1/ready",
        Some(KEY),
        "",
    )
    .await;
    assert_eq!(
        (status, body.as_slice()),
        (StatusCode::OK, b"true".as_slice())
    );
    let unkeyed = request("GET", "/lemonfiber/adapter/v1/ready", None, "");
    assert!(unkeyed.headers().is_empty());
    assert_eq!(
        answered(router(), unkeyed).await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[test]
#[should_panic(expected = "makes no request")]
fn what_makes_no_request_is_caught() {
    let _ = request("NOT A METHOD", "/", None, "");
}
