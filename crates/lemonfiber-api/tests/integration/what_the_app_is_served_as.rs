//! What a browser is told the app's files are, and what it may do with them.
//!
//! Which file a path names is settled in the core and proven there. What is held
//! still here is everything a browser acts on: the type, which decides whether a
//! stylesheet is applied or downloaded; the caching, which decides whether an old
//! app can outlive the binary that served it; and the two headers that stop a page
//! holding a token from being sniffed or framed.
//!
//! The app served here is the same fixture the core reads, because it stands in
//! for the same absent submodule. Two fixtures for one missing thing would be two
//! things to keep in step.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use axum::body::to_bytes;
use axum::http::{StatusCode, header};
use lemonfiber_api::frontend::{
    absent, content_type, missing, page, page_playing, playing_from, routes, served, unanswered,
};
use lemonfiber_core::frontend::{Asset, LARGEST_FLAG, LARGEST_MIB, Source};
use lemonfiber_core::screening::Origin;

/// The app a build would embed, read from disk instead.
fn app() -> Source {
    Source::on_disk(
        PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../lemonfiber-core/tests/fixtures/frontend"
        )),
        LARGEST_MIB,
    )
}

/// What a header on a response says, as text.
fn said(response: &axum::http::Response<axum::body::Body>, name: header::HeaderName) -> String {
    response
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn each_kind_of_file_is_named_as_the_kind_it_is() {
    for (file, kind) in [
        ("index.html", "text/html; charset=utf-8"),
        ("app.css", "text/css; charset=utf-8"),
        ("app.js", "text/javascript; charset=utf-8"),
        ("app.mjs", "text/javascript; charset=utf-8"),
        ("app.js.map", "application/json"),
        ("site.webmanifest", "application/manifest+json"),
        ("logo.svg", "image/svg+xml"),
        ("shot.png", "image/png"),
        ("shot.jpg", "image/jpeg"),
        ("shot.jpeg", "image/jpeg"),
        ("shot.webp", "image/webp"),
        ("shot.avif", "image/avif"),
        ("favicon.ico", "image/x-icon"),
        ("body.woff2", "font/woff2"),
        ("body.woff", "font/woff"),
        ("body.ttf", "font/ttf"),
        ("engine.wasm", "application/wasm"),
        ("notes.txt", "text/plain; charset=utf-8"),
    ] {
        assert_eq!(content_type(Path::new(file)), kind, "{file}");
    }
}

#[test]
fn a_kind_this_surface_does_not_know_is_handed_over_rather_than_guessed_at() {
    // A wrong type is acted on; an unknown one is downloaded, which is the safe
    // direction for a file this surface did not expect to be serving.
    assert_eq!(
        content_type(Path::new("something.zzz")),
        "application/octet-stream"
    );
    assert_eq!(
        content_type(Path::new("no-extension")),
        "application/octet-stream"
    );
}

#[test]
fn the_kind_is_read_however_the_name_was_capitalised() {
    assert_eq!(
        content_type(Path::new("INDEX.HTML")),
        "text/html; charset=utf-8"
    );
}

#[tokio::test]
async fn the_page_is_the_app_itself() {
    let response = page(Some(app()), "/");
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        said(&response, header::CONTENT_TYPE),
        "text/html; charset=utf-8"
    );

    let body = to_bytes(response.into_body(), usize::MAX).await;
    let text = String::from_utf8(body.map(|bytes| bytes.to_vec()).unwrap_or_default());
    assert!(text.unwrap_or_default().contains("<!doctype html>"));
}

#[tokio::test]
async fn a_file_the_app_holds_is_served_as_what_it_is() {
    let response = page(Some(app()), "/assets/app.js");
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        said(&response, header::CONTENT_TYPE),
        "text/javascript; charset=utf-8"
    );

    let body = to_bytes(response.into_body(), usize::MAX).await;
    let text = String::from_utf8(body.map(|bytes| bytes.to_vec()).unwrap_or_default());
    assert!(text.unwrap_or_default().contains("the app"));
}

#[test]
fn a_file_the_app_does_not_hold_is_absent_rather_than_the_page() {
    let response = page(Some(app()), "/assets/nothing.css");
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        said(&response, header::CONTENT_TYPE),
        "text/plain; charset=utf-8"
    );
}

#[test]
fn a_path_climbing_out_of_the_app_reaches_nothing() {
    for asked in ["/../Cargo.toml", "/assets/../../Cargo.toml"] {
        assert_eq!(
            page(Some(app()), asked).status(),
            StatusCode::NOT_FOUND,
            "{asked}"
        );
    }
}

#[tokio::test]
async fn a_build_carrying_no_app_says_so_rather_than_answering_with_nothing() {
    // Two different faults: a path nobody wrote, and a binary built without the
    // surface it is being asked for.
    for response in [page(None, "/"), absent()] {
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let body = to_bytes(response.into_body(), usize::MAX).await;
        let text = String::from_utf8(body.map(|bytes| bytes.to_vec()).unwrap_or_default());
        assert!(text.unwrap_or_default().contains("carries no web app"));
    }
}

#[tokio::test]
async fn a_directory_that_is_not_an_app_is_the_same_as_no_app_at_all() {
    let response = page(
        Some(Source::on_disk(
            PathBuf::from("/lemonfiber/no/such/app"),
            LARGEST_MIB,
        )),
        "/assets/app.js",
    );
    let body = to_bytes(response.into_body(), usize::MAX).await;
    let text = String::from_utf8(body.map(|bytes| bytes.to_vec()).unwrap_or_default());
    assert!(text.unwrap_or_default().contains("carries no web app"));
}

#[tokio::test]
async fn the_three_absences_do_not_say_the_same_thing() {
    // A file the app does not hold, a build with no app, and a path the
    // endpoints own: three different faults, and each is worth telling apart.
    let mut said = Vec::new();
    for response in [missing(), absent(), unanswered()] {
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let read = to_bytes(response.into_body(), usize::MAX).await;
        said.push(String::from_utf8(read.map(|bytes| bytes.to_vec()).unwrap_or_default()).ok());
    }
    said.sort();
    said.dedup();
    assert_eq!(said.len(), 3, "each says its own thing");
}

#[test]
fn nothing_the_app_is_served_with_may_be_kept() {
    // A browser holding yesterday's app is a browser drawing today's fields
    // under yesterday's meanings, and these bytes come out of memory anyway.
    for asked in ["/", "/assets/app.css", "/assets/nothing.css"] {
        assert_eq!(
            said(&page(Some(app()), asked), header::CACHE_CONTROL),
            "no-store",
            "{asked}"
        );
    }
}

#[test]
fn every_file_is_served_as_the_type_it_was_given_and_no_other() {
    for asked in ["/", "/assets/app.css", "/assets/nothing.css"] {
        assert_eq!(
            said(&page(Some(app()), asked), header::X_CONTENT_TYPE_OPTIONS),
            "nosniff",
            "{asked}"
        );
    }
}

#[test]
fn the_page_says_what_it_may_load_and_refuses_to_be_framed() {
    // It holds the token an operator was given, so what may surround it and what
    // it may reach are stated rather than left open.
    let policy = said(&page(Some(app()), "/"), header::CONTENT_SECURITY_POLICY);
    assert!(policy.contains("default-src 'self'"), "{policy}");
    assert!(policy.contains("frame-ancestors 'none'"), "{policy}");
    assert!(policy.contains("base-uri 'none'"), "{policy}");
}

#[test]
fn a_page_that_plays_from_the_front_door_may_load_from_it() {
    let door = Origin::of("https://watch.home.lan");
    assert!(door.is_some(), "a plain origin");
    let policy = said(
        &page_playing(Some(app()), "/", door.as_ref()),
        header::CONTENT_SECURITY_POLICY,
    );
    assert_eq!(Some(policy), door.as_ref().map(playing_from));
    let alone = said(
        &page_playing(Some(app()), "/", None),
        header::CONTENT_SECURITY_POLICY,
    );
    assert_eq!(
        alone,
        said(&page(Some(app()), "/"), header::CONTENT_SECURITY_POLICY)
    );
}

#[tokio::test]
async fn one_file_served_on_its_own_carries_the_same_guarantees() {
    let Ok(Some(asset)) = app().asset("/assets/app.css") else {
        unreachable!("the fixture holds a stylesheet");
    };
    let response = served(asset);
    assert_eq!(
        said(&response, header::CONTENT_TYPE),
        "text/css; charset=utf-8"
    );
    assert_eq!(said(&response, header::CACHE_CONTROL), "no-store");

    let body = to_bytes(response.into_body(), usize::MAX).await;
    let text = String::from_utf8(body.map(|bytes| bytes.to_vec()).unwrap_or_default());
    assert!(text.unwrap_or_default().contains("margin"));
}

/// A script as a binary carries it, for the one test that asks where its bytes go.
static COMPILED_IN: &[u8] = b"console.log('kept where it was compiled');";

#[tokio::test]
async fn a_file_compiled_into_the_binary_is_answered_from_where_it_sits() {
    // The bytes that come back are the ones in the binary, not a copy made for this
    // answer: a page load would otherwise allocate and copy the whole app every time.
    let asset = Asset {
        path: "assets/app.js".into(),
        bytes: Cow::Borrowed(COMPILED_IN),
    };
    let body = to_bytes(served(asset).into_body(), usize::MAX).await;
    let Ok(body) = body else {
        unreachable!("an answer this surface produces is one that can be read");
    };
    assert_eq!(body.as_ref(), COMPILED_IN);
    assert_eq!(
        body.as_ptr(),
        COMPILED_IN.as_ptr(),
        "the file was copied rather than answered from the binary"
    );
}

// ── The routes themselves, driven without a socket ────────────────────────────

/// What asking the app's routes for a path answers with.
async fn asked_for(app: Option<Source>, path: &str) -> (u16, String) {
    let request = axum::http::Request::builder()
        .uri(path)
        .body(axum::body::Body::empty());
    let Ok(request) = request else {
        unreachable!("a request built from a path that is already one cannot fail");
    };
    let served = tower::ServiceExt::oneshot(
        routes(app, std::sync::Arc::new(crate::idle::ctx())),
        request,
    )
    .await
    .ok();
    let Some(response) = served else {
        unreachable!("the router is infallible; its handlers answer rather than fail");
    };
    let status = response.status().as_u16();
    let read = to_bytes(response.into_body(), usize::MAX).await;
    let bytes = read.map(|bytes| bytes.to_vec()).unwrap_or_default();
    (status, String::from_utf8(bytes).unwrap_or_default())
}

#[tokio::test]
async fn every_path_the_endpoints_do_not_answer_reaches_the_app() {
    // One fallback rather than a route per file: the app's own router reads the
    // path once the page is loaded.
    for path in ["/", "/services/sonarr", "/settings/quality"] {
        let (status, body) = asked_for(Some(app()), path).await;
        assert_eq!(status, 200, "{path}");
        assert!(body.contains("<!doctype html>"), "{path}: {body}");
    }
}

#[tokio::test]
async fn a_file_the_routes_are_asked_for_arrives_as_that_file() {
    let (status, body) = asked_for(Some(app()), "/assets/app.js").await;
    assert_eq!(status, 200);
    assert!(body.contains("the app"), "{body}");
}

#[tokio::test]
async fn the_routes_of_a_build_with_no_app_say_there_is_none() {
    let (status, body) = asked_for(None, "/").await;
    assert_eq!(status, 404);
    assert!(body.contains("carries no web app"), "{body}");
}

#[tokio::test]
async fn a_path_the_endpoints_own_is_never_answered_with_the_app() {
    // A client fetching an endpoint that is not there is owed an absence.
    // Handing it a page instead arrives as a document it cannot parse, which
    // reads as the endpoint answering wrongly rather than as it not existing.
    for path in ["/api/status", "/api/actions/up", "/api/events"] {
        let (status, body) = asked_for(Some(app()), path).await;
        assert_eq!(status, 404, "{path}");
        assert!(
            body.contains("No endpoint answers this path"),
            "{path}: {body}"
        );
        assert!(!body.contains("<!doctype html>"), "{path}");
    }
}

#[tokio::test]
async fn a_path_that_merely_begins_like_one_is_still_the_app() {
    // The endpoints own what is below them, not every name that starts the same
    // way — the app is free to route `/apiary` for itself.
    let (status, body) = asked_for(Some(app()), "/apiary").await;
    assert_eq!(status, 200);
    assert!(body.contains("<!doctype html>"), "{body}");
}

/// A file of an app on disk larger than the operator allows is refused, with what to set
/// to serve it, and the page still says what it may load.
#[tokio::test]
async fn a_file_larger_than_the_operator_allows_is_refused_naming_the_setting() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("frontend-api-largest");
    let mib = 1024 * 1024;
    assert!(std::fs::write(dir.path().join("index.html"), "the page").is_ok());
    assert!(std::fs::write(dir.path().join("large.js"), vec![b'a'; mib + 1]).is_ok());
    let app = Source::on_disk(dir.path().to_path_buf(), 1);
    let response = page(Some(app), "/large.js");
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(
        response
            .headers()
            .contains_key(header::CONTENT_SECURITY_POLICY)
    );
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap_or_default();
    let said = String::from_utf8_lossy(&body);
    assert!(
        said.starts_with("large.js is larger than the 1 MiB"),
        "{said}"
    );
    assert!(said.contains(&format!("--{LARGEST_FLAG}")), "{said}");
}
