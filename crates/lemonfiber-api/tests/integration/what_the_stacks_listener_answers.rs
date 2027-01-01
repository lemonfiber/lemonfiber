//! The listener the stack's own containers reach answers two doors, each only to the keys
//! minted for it, and everything without one the same.

use lemonfiber_api::guard::Arrived;
use lemonfiber_core::ports::digest::sha256;
use tower::ServiceExt as _;

use crate::door::*;

/// The key the core handed the curator in these cases.
const TELLING: &str = "a-key-minted-for-the-curator-alone";

/// The key the core minted for the renderer in these cases.
const READING: &str = "a-key-minted-for-the-renderer-alone";

/// Where a service tells the core what happened.
const EVENTS: &str = "/api/notify/events";

/// A query the renderer asks.
const QUERY: &str = "/api/metrics/query/api/v1/query?query=vector(1)&time=60";

/// What the curator says happened.
const FAILED: &str = r#"{"event":"failed","name":"Severance"}"#;

/// A container on this machine, as the engine's bridge network names it.
const CONTAINER: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(172, 17, 0, 6));

/// The listener of a machine that handed out both keys, each request given `within`.
fn a_listener(named: &str, within: Duration) -> axum::Router {
    let admission = keeping(&format!("listener-{named}"));
    let mut ctx = world(Some(admission.to_path_buf()), Chance::exactly(None));
    let env = a_directory(&format!("listener-env-{named}")).within(".env");
    if let Some(dir) = env.parent() {
        let _ = fs::create_dir_all(dir);
        let told = serde_json::json!({
            "schema": 1,
            "written_by": "0.1.0",
            "keys": { "curator": sha256(TELLING) },
        });
        let read = serde_json::json!({
            "schema": 1,
            "written_by": "0.1.0",
            "key": sha256(READING),
        });
        let _ = fs::write(dir.join("notify-events.json"), told.to_string());
        let _ = fs::write(dir.join("metrics-renderer.json"), read.to_string());
    }
    ctx.settings.env_file = Some(env.to_path_buf());
    lemonfiber_api::listener::routes(&ctx.holding(env).holding(admission), within)
}

/// What a listener answered: its status, its headers and its body.
type Answered = (StatusCode, axum::http::HeaderMap, String);

/// What `router` answers `method` of `path` carrying `key` and `body` as JSON, over TLS where
/// `encrypted`.
async fn answer(
    router: &axum::Router,
    asked: (&str, &str),
    presented: (Option<&str>, bool),
    body: Body,
) -> Answered {
    answer_to(router, asked, presented, ("application/json", body)).await
}

/// What `router` answers `method` of `path` carrying `key` and `body` as `kind`, over TLS
/// where `encrypted`.
async fn answer_to(
    router: &axum::Router,
    (method, path): (&str, &str),
    (key, encrypted): (Option<&str>, bool),
    (kind, body): (&str, Body),
) -> Answered {
    let mut building = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "whatever.example:1")
        .header(header::CONTENT_TYPE, kind);
    if let Some(key) = key {
        building = building.header(header::AUTHORIZATION, format!("Bearer {key}"));
    }
    let Ok(mut request) = building.body(body) else {
        unreachable!("the request a test writes is one that can be built")
    };
    request.extensions_mut().insert(Arrived {
        from: CONTAINER,
        encrypted,
    });
    let Ok(response) = router.clone().oneshot(request).await;
    let (parts, body) = response.into_parts();
    let read = to_bytes(body, 64 * 1024).await.unwrap_or_default();
    (
        parts.status,
        parts.headers,
        String::from_utf8_lossy(&read).into_owned(),
    )
}

/// Long enough for every request of these cases.
const ENOUGH: Duration = Duration::from_secs(30);

#[tokio::test]
async fn each_door_answers_the_keys_minted_for_it() {
    let router = a_listener("keyed", ENOUGH);

    let (told, _, _) = answer(
        &router,
        ("POST", EVENTS),
        (Some(TELLING), true),
        Body::from(FAILED),
    )
    .await;
    let (read, _, said) = answer(
        &router,
        ("GET", QUERY),
        (Some(READING), true),
        Body::empty(),
    )
    .await;

    assert_eq!(told, StatusCode::NO_CONTENT);
    assert_eq!(read, StatusCode::OK, "{said}");
    assert!(said.contains(r#""status":"success""#), "{said}");
}

/// The same refusal byte for byte, whatever is missing or wrong: no key, a guess, the other
/// door's key, a key in the clear, a body that is no event, and a method the door has not.
#[tokio::test]
async fn whatever_comes_without_its_key_is_answered_the_same_bare_refusal() {
    let router = a_listener("refused", ENOUGH);
    let a_mebibyte: &'static str = "x".repeat(1024 * 1024).leak();
    let mut refusals = Vec::new();
    for (asked, presented, body) in [
        (("POST", EVENTS), (None, true), FAILED),
        (("POST", EVENTS), (Some("a-guess"), true), FAILED),
        (("POST", EVENTS), (Some(""), true), FAILED),
        (("POST", EVENTS), (Some(READING), true), FAILED),
        (("POST", EVENTS), (Some(TELLING), false), FAILED),
        (("POST", EVENTS), (None, true), "not an event"),
        (("DELETE", EVENTS), (None, true), ""),
        (("GET", QUERY), (None, true), ""),
        (("GET", QUERY), (Some(TELLING), true), ""),
        (("GET", QUERY), (Some(READING), false), ""),
        (("PUT", QUERY), (Some("a-guess"), true), ""),
        (("POST", QUERY), (None, true), "query=vector(1)"),
        (("POST", QUERY), (Some("a-guess"), true), FAILED),
        (("POST", QUERY), (None, true), a_mebibyte),
        (("POST", EVENTS), (None, true), a_mebibyte),
        (("POST", EVENTS), (Some("a-guess"), true), a_mebibyte),
    ] {
        refusals.push(answer(&router, asked, presented, Body::from(body)).await);
    }
    let Some(first) = refusals.first() else {
        unreachable!("the cases above are asked")
    };
    assert_eq!(first.0, StatusCode::UNAUTHORIZED);
    assert_eq!(first.2, "");
    for refusal in &refusals {
        assert_eq!(refusal, first);
    }
}

/// The key is judged before a byte of the body is read: a body that never arrives holds
/// nothing up, and is waited for only once the key has opened the door.
#[tokio::test]
async fn the_key_is_judged_before_the_body_is_read() {
    let router = a_listener("unread", Duration::from_millis(500));
    let never = || {
        Body::from_stream(futures_util::stream::pending::<
            Result<axum::body::Bytes, std::io::Error>,
        >())
    };

    for (path, refusal) in [
        (EVENTS, StatusCode::UNAUTHORIZED),
        (QUERY, StatusCode::UNAUTHORIZED),
        ("/api/actions/stack-up", StatusCode::NOT_FOUND),
    ] {
        let refused = tokio::time::timeout(
            Duration::from_millis(250),
            answer(&router, ("POST", path), (Some("a-guess"), true), never()),
        )
        .await;
        assert_eq!(refused.map(|(status, _, _)| status), Ok(refusal), "{path}");
    }

    let (slow, _, said) = answer(&router, ("POST", EVENTS), (Some(TELLING), true), never()).await;
    assert_eq!(slow, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(said, "");
}

#[tokio::test]
async fn every_other_path_is_not_there_with_a_key_or_without() {
    let router = a_listener("elsewhere", ENOUGH);
    for path in [
        "/",
        "/index.html",
        "/api/session",
        "/api/stack",
        "/api/events",
        "/api/metrics",
        "/api/metrics/query",
        "/api/metrics/query/api/v1/targets",
        "/api/metrics/query/api/v1/metadata",
        "/api/notify/events/more",
        "/api/actions/stack-up",
    ] {
        for key in [None, Some(READING), Some(TELLING)] {
            for method in ["GET", "POST"] {
                let (status, _, said) =
                    answer(&router, (method, path), (key, true), Body::empty()).await;
                assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
                assert_eq!(said, "", "{method} {path}");
            }
        }
    }
}

#[tokio::test]
async fn with_its_key_a_door_still_takes_only_its_own_method_and_a_body_of_its_size() {
    let router = a_listener("shaped", ENOUGH);
    let (method, _, _) = answer(
        &router,
        ("GET", EVENTS),
        (Some(TELLING), true),
        Body::empty(),
    )
    .await;
    let large = format!(r#"{{"event":"failed","name":"{}"}}"#, "x".repeat(65 * 1024));
    let (oversized, _, _) = answer(
        &router,
        ("POST", EVENTS),
        (Some(TELLING), true),
        Body::from(large),
    )
    .await;

    assert_eq!(method, StatusCode::METHOD_NOT_ALLOWED);
    assert!(oversized.is_client_error(), "{oversized}");
}

/// A renderer that posts its queries as forms is answered here as one that asks in the
/// address, up to the most a form may hold; without its key a form is the same bare refusal
/// as anything else, however large.
#[tokio::test]
async fn a_query_posted_as_a_form_is_answered_with_the_key_and_up_to_its_size() {
    let router = a_listener("posted", ENOUGH);
    let form = "application/x-www-form-urlencoded";
    let base = "/api/metrics/query/api/v1";
    let post = |path: String, key: Option<&'static str>, kind: &'static str, body: String| {
        let router = router.clone();
        async move {
            answer_to(
                &router,
                ("POST", &path),
                (key, true),
                (kind, Body::from(body)),
            )
            .await
        }
    };
    for (read, asking) in [
        ("query", "query=vector(1)&time=60"),
        ("query_range", "query=vector(2)&start=0&end=60&step=60"),
        ("labels", "start=0&end=60"),
        ("series", "match[]=up"),
    ] {
        let path = format!("{base}/{read}");
        let asked = format!("{path}?{asking}");
        let (fetched, _, there) = answer(
            &router,
            ("GET", &asked),
            (Some(READING), true),
            Body::empty(),
        )
        .await;
        let (posted, _, said) = post(path, Some(READING), form, asking.to_owned()).await;
        assert_eq!((posted, &said), (fetched, &there), "{read}");
        assert_eq!(posted, StatusCode::OK, "{read}: {said}");
    }
    let (labelled, _, named) = answer(
        &router,
        ("GET", &format!("{base}/label/job/values")),
        (Some(READING), true),
        Body::empty(),
    )
    .await;
    assert_eq!(labelled, StatusCode::OK, "{named}");

    let largest = 64 * 1024;
    let padded = |length: usize| {
        let asking = "query=vector(1)&time=60&pad=";
        format!("{asking}{}", "a".repeat(length - asking.len()))
    };
    let path = || format!("{base}/query");
    let (fits, _, said) = post(path(), Some(READING), form, padded(largest)).await;
    assert_eq!(fits, StatusCode::OK, "{said}");
    let (over, _, _) = post(path(), Some(READING), form, padded(largest + 1)).await;
    assert_eq!(over, StatusCode::PAYLOAD_TOO_LARGE);
    let (untyped, _, _) = post(path(), Some(READING), "text/plain", padded(largest)).await;
    assert_eq!(untyped, StatusCode::UNSUPPORTED_MEDIA_TYPE);

    let refusal = answer(&router, ("GET", QUERY), (None, true), Body::empty()).await;
    assert_eq!(refusal.0, StatusCode::UNAUTHORIZED);
    for (key, kind, length) in [
        (None, form, largest),
        (None, form, 1024 * 1024),
        (Some("a-guess"), form, largest + 1),
        (Some(TELLING), form, largest),
        (None, "text/plain", largest),
    ] {
        assert_eq!(post(path(), key, kind, padded(length)).await, refusal);
    }
}

/// Wrong keys earn a service holding the right one no wait.
#[tokio::test]
async fn guesses_never_hold_back_the_service_holding_the_key() {
    let router = a_listener("guessed", ENOUGH);
    for _ in 0..50 {
        let (status, _, _) = answer(
            &router,
            ("GET", QUERY),
            (Some("a-guess"), true),
            Body::empty(),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    let (read, _, said) = answer(
        &router,
        ("GET", QUERY),
        (Some(READING), true),
        Body::empty(),
    )
    .await;
    assert_eq!(read, StatusCode::OK, "{said}");
}

/// Many queries at once wait their turn and are each answered.
#[tokio::test]
async fn a_dashboards_queries_asked_at_once_are_each_answered() {
    let router = a_listener("at-once", ENOUGH);
    let asked = (0..24).map(|_| {
        answer(
            &router,
            ("GET", QUERY),
            (Some(READING), true),
            Body::empty(),
        )
    });
    for (status, _, said) in futures_util::future::join_all(asked).await {
        assert_eq!(status, StatusCode::OK, "{said}");
    }
}
