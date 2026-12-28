use lemonfiber_fixtures::http::{Answer, Fake};
use serde_json::json;

use super::checking::checked;
use super::{answering, engine, failed_at, posted, recorded, source, FRONTED};

/// The digest `FRONTED` pins its upstream by.
pub(super) const UPSTREAM: &str =
    "sha256:aefb67e6a7ff1debdd154a78a7bbb780fd0c873d8639210a7f6a2016ad2b35db";

const ANOTHER: &str = "sha256:2222222222222222222222222222222222222222222222222222222222222222";

/// The adapter naming `release` of its upstream, recorded at `digest`, as the one it
/// supports.
pub(super) fn listing(digest: &str, release: &str) -> (&'static str, Vec<Answer>) {
    let about = json!({
        "speaks": ["subtitles.fetch@1"],
        "upstream": "Jellyfin",
        "releases": [{ "version": release, "digest": digest }],
    });
    (
        "/lemonfiber/adapter/v1/about",
        vec![Answer::served(200, "application/json", &about.to_string())],
    )
}

/// `FRONTED` with its upstream's image built on release 10.11.11 of another's.
fn built_on() -> String {
    FRONTED.replace(
        "tag         = \"10.11.11\"\n",
        "tag         = \"main-0123456789ab\"\nbuilt_on    = { image = \"docker.io/jellyfin/jellyfin\", release = \"10.11.11\" }\n",
    )
}

/// What a check of the plugin `manifest` declares failed at, against an adapter answering
/// `about`, and how many cases it asked that adapter.
async fn failing(
    name: &str,
    manifest: &str,
    about: (&'static str, Vec<Answer>),
) -> (Vec<(String, String)>, usize) {
    let at = source(name, manifest);
    let http = Fake::by_path_in_turn(vec![
        ("/health", vec![Answer::reply(200, "ok")]),
        (
            "/lemonfiber/adapter/v1/ready",
            vec![Answer::reply(200, "true")],
        ),
        about,
    ]);
    let read = checked(&at, &engine(), &http, None).await;
    assert!(!read.holds, "{read:?}");
    (failed_at(&read), posted(&http, "/watching").len())
}

fn at_its_account(why: &str) -> Vec<(String, String)> {
    vec![("what the adapter says of itself".to_owned(), why.to_owned())]
}

#[tokio::test(start_paused = true)]
async fn a_check_refuses_an_adapter_listing_another_release_than_its_upstream_is_built_on() {
    let (failed, asked) = failing(
        "listed-image-tag",
        &built_on(),
        listing(UPSTREAM, "main-0123456789ab"),
    )
    .await;
    assert_eq!(
        failed,
        at_its_account(&format!(
            "it lists release main-0123456789ab at {UPSTREAM}, and jellyfin is built on \
             docker.io/jellyfin/jellyfin 10.11.11"
        ))
    );
    assert_eq!(asked, 0);
}

#[tokio::test(start_paused = true)]
async fn a_check_refuses_an_adapter_listing_a_release_at_another_digest() {
    let (failed, asked) = failing("listed-elsewhere", FRONTED, listing(ANOTHER, "10.11.10")).await;
    assert_eq!(
        failed,
        at_its_account(&format!(
            "it lists no release recorded at {UPSTREAM}, the digest jellyfin is pinned by; it \
             lists release 10.11.10 at {ANOTHER}, and its recordings were taken from {UPSTREAM} \
             alone"
        ))
    );
    assert_eq!(asked, 0);
}

#[tokio::test(start_paused = true)]
async fn a_check_refuses_an_adapter_that_does_not_say_what_it_lists() {
    let (failed, asked) = failing(
        "listed-unsaid",
        FRONTED,
        ("/lemonfiber/adapter/v1/about", vec![Answer::reply(401, "")]),
    )
    .await;
    assert!(
        matches!(failed.as_slice(), [(step, why)]
            if step == "what the adapter says of itself"
                && why.ends_with("rejected the credential")),
        "{failed:?}"
    );
    assert_eq!(asked, 0);
}

#[tokio::test]
async fn a_recording_taken_anew_does_not_ask_an_adapter_what_it_lists() {
    let at = source("listed-anew", FRONTED);
    let http = answering();
    let read = recorded(&at, &engine(), &http, Some(7)).await;
    assert_eq!(failed_at(&read), Vec::new());
    assert!(posted(&http, "/lemonfiber/adapter/v1/about").is_empty());
}
