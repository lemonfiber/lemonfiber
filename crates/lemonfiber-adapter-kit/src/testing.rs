//! What an adapter's own tests ask of the kit it serves through: a request under a key, its
//! answer read whole, and the answers every adapter owes the core alike.

use axum::body::{to_bytes, Body};
use axum::http::{header, Request, StatusCode};
use axum::Router;
use lemonfiber_contract::adapter::{about_path, ready_path, About};
use lemonfiber_contract::carrying::carries_a_secret;
use lemonfiber_contract::wire::{Kind, UNREPEATED};
use lemonfiber_contract::Refusal;
use tower::ServiceExt as _;

mod offering;

pub use offering::unborne;

/// The plugin's key an adapter is served under in a test.
pub const KEY: &str = "the-plugin-s-key-in-a-test";

/// A key that is not the plugin's.
const ANOTHER: &str = "a-key-that-is-not-the-plugin-s";

/// An operation of a capability no adapter speaks.
const UNSPOKEN: &str = "/lemonfiber/nothing.spoken/v1/anything";

/// `method` at `path`, carrying `key` as its bearer where there is one, and `body`.
///
/// # Panics
///
/// Where `method` and `path` make no request.
#[must_use]
pub fn request(method: &str, path: &str, key: Option<&str>, body: &str) -> Request<Body> {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(key) = key {
        request = request.header(header::AUTHORIZATION, format!("Bearer {key}"));
    }
    let built = request.body(Body::from(body.to_owned()));
    assert!(built.is_ok(), "{method} {path} makes no request");
    built.unwrap_or_default()
}

/// What `router` answers `request`: its status, and its body read whole.
///
/// # Panics
///
/// Where the adapter refuses an operation a secret may cross in with a sentence it did not say is
/// its own, which nobody is shown then: [`crate::guarding`] says how it does.
pub async fn answered(router: Router, request: Request<Body>) -> (StatusCode, Vec<u8>) {
    let path = request.uri().path().to_owned();
    let Ok(response) = router.oneshot(request).await;
    let status = response.status();
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .map(|bytes| bytes.to_vec())
        .unwrap_or_default();
    assert!(
        !lost_its_reason(&path, &body),
        "{path} is refused for a reason that is left out: say it as the adapter's own, as with \
         `Endpoint::refused_itself`"
    );
    (status, body)
}

/// Whether `body` refuses the operation at `path`, one a secret may cross in, and the adapter's
/// sentence was left out of it.
fn lost_its_reason(path: &str, body: &[u8]) -> bool {
    let mut parts = path.trim_start_matches("/lemonfiber/").split('/');
    let (Some(capability), Some(_), Some(operation)) = (parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    carries_a_secret(capability, operation)
        && serde_json::from_slice::<Refusal>(body)
            .is_ok_and(|refusal| refusal.detail == UNREPEATED && refusal.kind != Kind::NotAsked)
}

/// What `router` answers `method` at `path`, under `key` where there is one, carrying
/// `body`.
///
/// # Panics
///
/// Where `method` and `path` make no request.
pub async fn asked(
    router: Router,
    method: &str,
    path: &str,
    key: Option<&str>,
    body: &str,
) -> (StatusCode, Vec<u8>) {
    answered(router, request(method, path, key, body)).await
}

/// That the adapter `router` makes afresh for each request, served under [`KEY`], says
/// it is `about` under that key, answers nothing without it or under another, and
/// refuses as unknown an operation of a capability it does not speak.
///
/// # Panics
///
/// Where it does not.
pub async fn answers_under_its_key_alone(router: impl Fn() -> Router, about: &About) {
    let (status, body) = asked(router(), "GET", &about_path(), Some(KEY), "").await;
    assert_eq!(status, StatusCode::OK, "what it is, under the plugin's key");
    assert_eq!(
        serde_json::from_slice::<About>(&body).ok().as_ref(),
        Some(about),
        "what it says it is"
    );
    for key in [None, Some(""), Some(ANOTHER)] {
        for (method, path) in [
            ("GET", about_path()),
            ("GET", ready_path()),
            ("POST", UNSPOKEN.to_owned()),
        ] {
            let (status, _) = asked(router(), method, &path, key, "{}").await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{path} under {key:?}");
        }
    }
    let (status, _) = asked(router(), "POST", UNSPOKEN, Some(KEY), "{}").await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "{UNSPOKEN} under the plugin's key"
    );
}

#[cfg(test)]
mod tests;
