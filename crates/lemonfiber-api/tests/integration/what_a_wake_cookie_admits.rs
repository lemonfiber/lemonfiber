//! What the wake cookie a sign-in hands a browser admits, and everything it does not.
//!
//! A browser sends a host's cookies to every port on that host, so the cookie carries a
//! wake secret rather than the session's own, and admits confirming a wake and reading
//! one, from the surface's own origin, and nothing else.

use std::net::{IpAddr, SocketAddr};

use axum::http::Method;
use lemonfiber_api::admission::waking::{WAKE_COOKIE, WAKE_HEADER, WAKE_HEADER_SAYS};
use lemonfiber_api::guard::Arrived;
use lemonfiber_api::router::served;
use tower::ServiceExt as _;

use crate::door::*;
use crate::what_a_key_admits::{code, HERE, NEXT_DOOR};

/// Where a wake nobody sent is read.
const A_WAKE: &str = "/api/wakes/w1";

/// Where a wake is confirmed.
const WOKEN: &str = "/api/actions/push-woken";

/// What confirming a wake nobody sent carries.
const CONFIRMING: &str = r#"{"name":"pixel","id":"w1"}"#;

/// What one request was answered with, and every cookie it set.
struct Sent {
    answer: Answer,
    set: Vec<String>,
}

/// A surface keeping the password, its randomness turning so no two secrets it draws
/// are alike.
fn a_surface(named: &str) -> (axum::Router, Scratch) {
    let kept = keeping(&format!("wake-{named}"));
    let ctx = world(Some(kept.to_path_buf()), Chance::turning(1));
    let (router, _) = surface(ctx, &unhoused());
    (router, kept)
}

/// One request from `from` over plain HTTP, carrying `pairs` and `body`.
async fn sent_from(
    router: &axum::Router,
    from: IpAddr,
    method: &str,
    path: &str,
    pairs: &[(&str, &str)],
    body: &str,
) -> Sent {
    let mut building = Request::builder()
        .method(method)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json");
    for (name, value) in from_here() {
        building = building.header(name, value);
    }
    for (name, value) in pairs {
        building = building.header(*name, *value);
    }
    let Ok(mut request) = building.body(Body::from(body.to_owned())) else {
        unreachable!("the request a test writes is one that can be built")
    };
    request.extensions_mut().insert(Arrived {
        from,
        encrypted: false,
    });
    request
        .extensions_mut()
        .insert(axum::extract::ConnectInfo(SocketAddr::new(from, 50_000)));
    let Ok(response) = router.clone().oneshot(request).await;
    let status = response.status();
    let set = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .map(str::to_owned)
        .collect();
    let Ok(read) = to_bytes(response.into_body(), 64 * 1024).await else {
        unreachable!("an answer this surface produces is one that can be read")
    };
    Sent {
        answer: Answer {
            status,
            body: String::from_utf8_lossy(&read).into_owned(),
            left: None,
        },
        set,
    }
}

/// One request from this machine.
async fn sent(
    router: &axum::Router,
    method: &str,
    path: &str,
    pairs: &[(&str, &str)],
    body: &str,
) -> Sent {
    sent_from(router, HERE, method, path, pairs, body).await
}

/// The operator signed in from `from`: the session's secret, and the wake secret its
/// cookie carries, where one was set.
async fn signed_in_from(router: &axum::Router, from: IpAddr) -> (String, Option<String>) {
    let opened = sent_from(router, from, "POST", SESSION, &[], &offering(&chosen())).await;
    assert_eq!(
        opened.answer.status,
        StatusCode::OK,
        "{}",
        opened.answer.body
    );
    let token = session(&opened.answer.body);
    assert!(!token.is_empty(), "{}", opened.answer.body);
    let wake = opened
        .set
        .iter()
        .filter_map(|cookie| cookie.strip_prefix(&format!("{WAKE_COOKIE}=")))
        .filter_map(|rest| rest.split(';').next())
        .map(str::to_owned)
        .next();
    (token, wake)
}

/// The operator signed in from this machine.
pub(crate) async fn signed_in(router: &axum::Router) -> (String, String) {
    let (token, wake) = signed_in_from(router, HERE).await;
    (token, wake.unwrap_or_default())
}

/// The header a request carrying `wake` as its cookie names it in.
fn cookie(wake: &str) -> String {
    format!("other=1; {WAKE_COOKIE}={wake}")
}

/// The surface's own origin.
fn here() -> String {
    format!("http://127.0.0.1:{PORT}")
}

/// Whether an answer clears the wake cookie.
fn clears(sent: &Sent) -> bool {
    sent.set
        .iter()
        .any(|cookie| cookie.starts_with(&format!("{WAKE_COOKIE}=; Max-Age=0;")))
}

/// A sign-in from this machine sets the cookie, carrying a secret that is not the
/// session's, under every attribute the contract names; one over plain HTTP from another
/// machine sets none and is answered by the header alone.
#[tokio::test]
async fn a_sign_in_hands_a_wake_secret_and_never_the_sessions_own() {
    let (router, _kept) = a_surface("handed");
    let opened = sent(&router, "POST", SESSION, &[], &offering(&chosen())).await;
    let token = session(&opened.answer.body);
    assert!(!token.is_empty(), "{}", opened.answer.body);
    let [set] = opened.set.as_slice() else {
        unreachable!("one cookie is set: {:?}", opened.set)
    };
    assert!(set.starts_with(&format!("{WAKE_COOKIE}=")), "{set}");
    for attribute in [
        "HttpOnly",
        "Secure",
        "SameSite=Strict",
        "Path=/",
        "Max-Age=43200",
    ] {
        assert!(
            set.split("; ").any(|said| said == attribute),
            "{attribute} in {set}"
        );
    }
    assert!(!set.contains("Domain"), "{set}");
    assert!(
        !set.contains(&token),
        "the session's secret was set as a cookie: {set}"
    );
    let carried = set
        .trim_start_matches(&format!("{WAKE_COOKIE}="))
        .split(';')
        .next()
        .unwrap_or_default();
    assert!(!carried.is_empty(), "{set}");
    assert!(
        !opened.answer.body.contains(carried),
        "the envelope carried the wake secret"
    );

    let (open, wake) = signed_in_from(&router, NEXT_DOOR).await;
    assert!(!open.is_empty());
    assert_eq!(
        wake, None,
        "a cookie was set over plain HTTP from another machine"
    );
}

/// The cookie admits reading a wake and confirming one as the session it was drawn
/// beside, answered as that session's own header is.
#[tokio::test]
async fn the_cookie_admits_the_two_wake_routes_as_its_session() {
    let (router, _kept) = a_surface("admits");
    let (token, wake) = signed_in(&router).await;
    let cookie = cookie(&wake);
    let origin = here();
    let by_cookie = [
        ("cookie", cookie.as_str()),
        ("origin", origin.as_str()),
        ("sec-fetch-site", "same-origin"),
        (WAKE_HEADER, WAKE_HEADER_SAYS),
    ];
    let by_header = [(TOKEN_HEADER, token.as_str()), ("origin", origin.as_str())];

    for (method, path, body) in [("GET", A_WAKE, ""), ("POST", WOKEN, CONFIRMING)] {
        let by_the_cookie = sent(&router, method, path, &by_cookie, body).await;
        let by_the_header = sent(&router, method, path, &by_header, body).await;
        assert_ne!(
            by_the_cookie.answer.status,
            StatusCode::UNAUTHORIZED,
            "{}",
            by_the_cookie.answer.body
        );
        assert!(
            !code(&by_the_cookie.answer).starts_with("ADMIT"),
            "{}",
            by_the_cookie.answer.body
        );
        assert_eq!(
            (by_the_cookie.answer.status, code(&by_the_cookie.answer)),
            (by_the_header.answer.status, code(&by_the_header.answer)),
            "{method} {path}: {}",
            by_the_cookie.answer.body
        );
        assert!(by_the_cookie.set.is_empty(), "{:?}", by_the_cookie.set);
    }
    let read = sent(&router, "GET", A_WAKE, &[("cookie", cookie.as_str())], "").await;
    assert_eq!(code(&read.answer), "PUSH-7", "{}", read.answer.body);
}

/// Every route but those two reads no cookie: carrying the wake cookie it is answered as
/// it is carrying nothing.
#[tokio::test]
async fn the_cookie_is_refused_on_every_other_route() {
    let (router, _kept) = a_surface("refused");
    let (_, wake) = signed_in(&router).await;
    let cookie = cookie(&wake);
    let origin = here();
    let mut asked = 0;
    for route in served() {
        let path = route
            .path
            .split('/')
            .map(|segment| {
                if segment.starts_with('{') {
                    "w1"
                } else {
                    segment
                }
            })
            .collect::<Vec<_>>()
            .join("/");
        let woken = (route.method == Method::POST && path == WOKEN)
            || (route.method == Method::GET && path == A_WAKE);
        if woken || route.path == SESSION {
            continue;
        }
        let method = route.method.as_str();
        let bare = [("origin", origin.as_str()), (WAKE_HEADER, WAKE_HEADER_SAYS)];
        let carrying = [
            ("cookie", cookie.as_str()),
            ("origin", origin.as_str()),
            (WAKE_HEADER, WAKE_HEADER_SAYS),
        ];
        let with = sent(&router, method, &path, &carrying, "{}").await;
        let without = sent(&router, method, &path, &bare, "{}").await;
        assert!(
            !with.answer.status.is_success(),
            "{method} {path}: {}",
            with.answer.body
        );
        assert_eq!(
            (with.answer.status, code(&with.answer)),
            (without.answer.status, code(&without.answer)),
            "{method} {path}"
        );
        assert!(with.set.is_empty(), "{method} {path}: {:?}", with.set);
        asked += 1;
    }
    assert!(asked > 50, "only {asked} routes were asked");
}

/// Where a request carries the token header, the header is what it is admitted or
/// refused by: a refused header never falls back to the cookie, and an admitted one is
/// not undone by a cookie nothing admits.
#[tokio::test]
async fn the_token_header_beats_the_cookie() {
    let (router, _kept) = a_surface("header");
    let (token, wake) = signed_in(&router).await;
    let good = cookie(&wake);
    let refused = sent(
        &router,
        "GET",
        A_WAKE,
        &[(TOKEN_HEADER, "not-a-session"), ("cookie", good.as_str())],
        "",
    )
    .await;
    assert_eq!(
        refused.answer.status,
        StatusCode::UNAUTHORIZED,
        "{}",
        refused.answer.body
    );
    assert!(refused.set.is_empty(), "{:?}", refused.set);

    let unknown = cookie("not-a-wake");
    let admitted = sent(
        &router,
        "GET",
        A_WAKE,
        &[(TOKEN_HEADER, token.as_str()), ("cookie", unknown.as_str())],
        "",
    )
    .await;
    assert_eq!(code(&admitted.answer), "PUSH-7", "{}", admitted.answer.body);
}

/// Confirming a wake by the cookie without the surface's own header is refused under a
/// code of its own, which is what a page on another origin could send.
#[tokio::test]
async fn confirming_a_wake_by_the_cookie_takes_the_surfaces_header() {
    let (router, _kept) = a_surface("csrf");
    let (_, wake) = signed_in(&router).await;
    let cookie = cookie(&wake);
    for header in [None, Some("token"), Some("")] {
        let mut pairs = vec![("cookie", cookie.as_str())];
        if let Some(said) = header {
            pairs.push((WAKE_HEADER, said));
        }
        let unasked = sent(&router, "POST", WOKEN, &pairs, CONFIRMING).await;
        assert_eq!(
            unasked.answer.status,
            StatusCode::FORBIDDEN,
            "{}",
            unasked.answer.body
        );
        assert_eq!(code(&unasked.answer), "ADMIT-20", "{}", unasked.answer.body);
    }
}

/// A cookie arriving from another origin, or a browser saying another site sent it,
/// admits nothing.
#[tokio::test]
async fn a_cookie_from_another_origin_admits_nothing() {
    let (router, _kept) = a_surface("origin");
    let (_, wake) = signed_in(&router).await;
    let cookie = cookie(&wake);
    let here = here();
    for (origin, site) in [
        ("https://evil.example", "cross-site"),
        ("http://127.0.0.1:8080", "same-site"),
        (here.as_str(), "cross-site"),
    ] {
        for (method, path, body) in [("GET", A_WAKE, ""), ("POST", WOKEN, CONFIRMING)] {
            let pairs = [
                ("cookie", cookie.as_str()),
                ("origin", origin),
                ("sec-fetch-site", site),
                (WAKE_HEADER, WAKE_HEADER_SAYS),
            ];
            let crossed = sent(&router, method, path, &pairs, body).await;
            assert!(
                crossed.answer.status.is_client_error(),
                "{method} {path} from {origin} {site}: {}",
                crossed.answer.body
            );
            assert_ne!(code(&crossed.answer), "PUSH-7", "{}", crossed.answer.body);
        }
    }
}

/// Signing out ends the session the header presents and clears the cookie, whose wake
/// secret then admits nothing and is cleared again where it is sent; signing out with
/// nothing presented is answered the same way.
#[tokio::test]
async fn signing_out_ends_the_session_and_clears_the_cookie() {
    let (router, _kept) = a_surface("out");
    let (token, wake) = signed_in(&router).await;
    let ended = sent(
        &router,
        "DELETE",
        SESSION,
        &[(TOKEN_HEADER, token.as_str())],
        "",
    )
    .await;
    assert_eq!(ended.answer.status, StatusCode::OK, "{}", ended.answer.body);
    let said: serde_json::Value = serde_json::from_str(&ended.answer.body).unwrap_or_default();
    assert_eq!(
        said.pointer("/kind"),
        Some(&serde_json::json!("signed-out"))
    );
    assert_eq!(said.pointer("/data/ended"), Some(&serde_json::json!(true)));
    assert!(clears(&ended), "{:?}", ended.set);

    let after = sent(
        &router,
        "GET",
        A_WAKE,
        &[(TOKEN_HEADER, token.as_str())],
        "",
    )
    .await;
    assert_eq!(
        after.answer.status,
        StatusCode::UNAUTHORIZED,
        "{}",
        after.answer.body
    );
    let cookie = cookie(&wake);
    let stale = sent(&router, "GET", A_WAKE, &[("cookie", cookie.as_str())], "").await;
    assert_eq!(
        stale.answer.status,
        StatusCode::UNAUTHORIZED,
        "{}",
        stale.answer.body
    );
    assert!(clears(&stale), "{:?}", stale.set);

    let again = sent(&router, "DELETE", SESSION, &[], "").await;
    assert_eq!(again.answer.status, StatusCode::OK, "{}", again.answer.body);
    let said: serde_json::Value = serde_json::from_str(&again.answer.body).unwrap_or_default();
    assert_eq!(said.pointer("/data/ended"), Some(&serde_json::json!(false)));
    assert!(clears(&again), "{:?}", again.set);
}

/// A wake secret this run never drew is refused as an unknown session is, and the
/// answer clears the cookie.
#[tokio::test]
async fn a_wake_secret_never_drawn_is_refused_and_cleared() {
    let (router, _kept) = a_surface("unknown");
    let cookie = cookie("never-drawn");
    let refused = sent(&router, "GET", A_WAKE, &[("cookie", cookie.as_str())], "").await;
    assert_eq!(
        refused.answer.status,
        StatusCode::UNAUTHORIZED,
        "{}",
        refused.answer.body
    );
    assert!(clears(&refused), "{:?}", refused.set);
}
