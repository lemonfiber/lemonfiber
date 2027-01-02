use axum::http::StatusCode;
use lemonfiber_contract::capabilities::subtitles::fetch;
use lemonfiber_contract::wire::Kind;
use lemonfiber_contract::{Refusal, Served};

use super::{KEY, answered, answers_under_its_key_alone, asked, request};
use crate::Kit;
use crate::tests::{about, statement};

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

#[tokio::test]
async fn what_is_no_operation_is_answered_as_it_is() {
    let (status, _) = asked(router(), "GET", "/elsewhere", Some(KEY), "").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[test]
#[should_panic(expected = "makes no request")]
fn what_makes_no_request_is_caught() {
    let _ = request("NOT A METHOD", "/", None, "");
}

async fn refused(operation: &str, detail: String) {
    let served = Served::new(fetch::CAPABILITY, fetch::MAJOR, move |_, _| {
        let refusal = Refusal::new(Kind::Refused, detail.clone());
        Box::pin(async move { Err(refusal) })
    });
    let router = Kit::new(KEY, statement()).serving(served).router();
    let path = format!("/lemonfiber/{}/v1/{operation}", fetch::CAPABILITY);
    asked(router, "POST", &path, Some(KEY), "{}").await;
}

#[tokio::test]
#[should_panic(expected = "is refused for a reason that is left out")]
async fn a_sentence_that_is_lost_where_a_secret_may_cross_is_caught() {
    refused("watch", "the folder is not there".to_owned()).await;
}

#[tokio::test]
async fn a_sentence_that_is_kept_is_not() {
    refused("watching", "the folder is not there".to_owned()).await;
}
