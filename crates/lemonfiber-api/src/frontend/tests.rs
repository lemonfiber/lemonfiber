use std::path::{Path, PathBuf};

use axum::http::StatusCode;
use lemonfiber_core::frontend::{Source, LARGEST_FLAG, LARGEST_MIB};
use lemonfiber_core::screening::Origin;

use super::{page, playing_from, POLICY};

/// A file the app's tree keeps for itself is never answered with, however the path
/// asking for it is spelled: a dot-led name is no file of the app, and an escaped dot
/// or a climb is not read as one.
#[tokio::test]
async fn a_file_the_apps_tree_keeps_for_itself_is_never_served() {
    let app = Source::on_disk(
        PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../lemonfiber-core/tests/fixtures/frontend"
        )),
        LARGEST_MIB,
    );
    let kept = std::fs::read(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../lemonfiber-core/tests/fixtures/frontend/.gitattributes"
    )))
    .unwrap_or_default();
    assert!(!kept.is_empty());
    for asked in [
        "/.gitattributes",
        "/assets/.gitattributes",
        "/.git",
        "/.well-known/x",
    ] {
        assert_eq!(
            page(Some(app), asked).status(),
            StatusCode::NOT_FOUND,
            "{asked}"
        );
    }
    for asked in [
        "/%2egitattributes",
        "/%2Egitattributes",
        "/assets/%2e%2e/.gitattributes",
        "/assets/../.gitattributes",
        "/%2e%2e/%2e%2e/.gitattributes",
        "/assets/%2e%2e/%2egitattributes",
        "/assets%2f..%2f.gitattributes",
    ] {
        let body = axum::body::to_bytes(page(Some(app), asked).into_body(), usize::MAX)
            .await
            .unwrap_or_default();
        assert_ne!(body.as_ref(), kept.as_slice(), "{asked}");
    }
}

/// A page playing from the front door may fetch and play media from it and nowhere new
/// besides, and keeps every other limit the page has.
#[test]
fn a_page_playing_from_the_front_door_loads_media_and_fetches_from_it_alone() {
    let policy = Origin::of("https://house.local:8920/watch?x=1")
        .as_ref()
        .map(playing_from)
        .unwrap_or_default();
    let directive = |name: &str| {
        policy
            .split(';')
            .map(str::trim)
            .find(|one| one.starts_with(name))
            .map(str::to_owned)
    };
    assert_eq!(
        directive("media-src").as_deref(),
        Some("media-src 'self' blob: https://house.local:8920")
    );
    assert_eq!(
        directive("connect-src").as_deref(),
        Some("connect-src 'self' https://house.local:8920")
    );
    for kept in [
        "default-src",
        "img-src",
        "style-src",
        "font-src",
        "base-uri",
        "frame-ancestors",
    ] {
        let page = POLICY
            .split(';')
            .map(str::trim)
            .find(|one| one.starts_with(kept));
        assert_eq!(directive(kept).as_deref(), page, "{kept}");
    }
}

/// Nothing that would widen the policy reaches it: an address whose host carries a
/// space, a `;`, a `*` or a quoted source is no origin a page plays from.
#[test]
fn a_hostile_front_door_never_reaches_the_policy() {
    for hostile in [
        "https://house.local; script-src *",
        "https://house.local;script-src",
        "https://*.house.local",
        "https://'unsafe-inline'",
        "https://house.local 'unsafe-inline'",
        "javascript://house.local",
        "data:text/html,hi",
        "house.local",
    ] {
        assert_eq!(Origin::of(hostile), None, "{hostile}");
    }
    let policy = Origin::of("http://192.168.1.4:8096")
        .as_ref()
        .map(playing_from)
        .unwrap_or_default();
    assert!(
        policy.contains("media-src 'self' blob: http://192.168.1.4:8096;"),
        "{policy}"
    );
    assert_eq!(policy.matches('*').count(), 0, "{policy}");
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
    assert!(response
        .headers()
        .contains_key(axum::http::header::CONTENT_SECURITY_POLICY));
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap_or_default();
    let said = String::from_utf8_lossy(&body);
    assert!(
        said.starts_with("large.js is larger than the 1 MiB"),
        "{said}"
    );
    assert!(said.contains(&format!("--{LARGEST_FLAG}")), "{said}");
}
