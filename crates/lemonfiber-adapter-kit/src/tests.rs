use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use lemonfiber_contract::adapter::{About, Release, Statement, KEY_FILE, UPSTREAM_FILE};
use lemonfiber_contract::capabilities::{media, subtitles::fetch};
use lemonfiber_contract::{wire, Reasoned, Served, Spoken};
use lemonfiber_fixtures::upstream::subtitles::WatchingNothing;
use lemonfiber_ports::media::Kind;
use lemonfiber_ports::service::{Failure, Subtitles as _};
use tower::ServiceExt as _;

use super::{key_in, same_secret, serve, serving, upstream_in, Kit, UPSTREAM_MOST};

mod signing_in;

pub(crate) const KEY: &str = "the-plugins-key";

/// What the adapter of these tests speaks.
const SPEAKS: [Spoken; 1] = [fetch::speaking(0)];

pub(crate) fn statement() -> Statement {
    Statement {
        speaks: &SPEAKS,
        upstream: "a solver",
        releases: vec![Release {
            version: "3.4".to_owned(),
            digest: "sha256:abc".to_owned(),
        }],
    }
}

pub(crate) fn about() -> About {
    statement().about()
}

pub(crate) fn kit() -> Kit {
    Kit::new(KEY, statement()).serving(fetch::served(Arc::new(WatchingNothing)))
}

/// What the kit answers `method` at `path`, carrying `key`, as its status, its type and
/// its body.
pub(crate) async fn asked(
    kit: Kit,
    method: &str,
    path: &str,
    key: Option<&str>,
) -> (StatusCode, String, String) {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(key) = key {
        request = request.header("authorization", format!("Bearer {key}"));
    }
    let response = kit
        .router()
        .oneshot(
            request
                .body(Body::from(r#"{"which":"tv"}"#))
                .unwrap_or_default(),
        )
        .await;
    let Ok(response) = response;
    let status = response.status();
    let sort = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    (status, sort, body)
}

#[tokio::test]
async fn an_operation_is_served_under_the_plugins_key() {
    let (status, sort, body) = asked(
        kit(),
        "POST",
        "/lemonfiber/subtitles.fetch/v1/watching",
        Some(KEY),
    )
    .await;
    assert_eq!(
        (status, sort.as_str()),
        (StatusCode::OK, "application/json")
    );
    assert_eq!(
        body,
        r#"{"enabled":false,"host":"","port":0,"keyed":false}"#
    );
}

#[tokio::test]
async fn nothing_is_answered_without_the_plugins_key() {
    for key in [None, Some(""), Some("the-plugins-kez"), Some("short")] {
        for (method, path) in [
            ("POST", "/lemonfiber/subtitles.fetch/v1/watching"),
            ("GET", "/lemonfiber/adapter/v1/about"),
            ("GET", "/lemonfiber/adapter/v1/ready"),
        ] {
            let (status, _, body) = asked(kit(), method, path, key).await;
            assert_eq!(
                (status, body.as_str()),
                (StatusCode::UNAUTHORIZED, ""),
                "{key:?} {path}"
            );
        }
    }
    let (status, _, _) = asked(
        Kit::new("", statement()),
        "GET",
        "/lemonfiber/adapter/v1/about",
        Some(""),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn an_operation_nothing_serves_is_refused_as_a_problem() {
    for path in [
        "/lemonfiber/subtitles.fetch/v2/watching",
        "/lemonfiber/media.serve/v1/title",
    ] {
        let (status, sort, body) = asked(kit(), "POST", path, Some(KEY)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(sort, "application/problem+json", "{path}");
        assert!(body.contains("unknown-operation"), "{path}: {body}");
    }
}

#[tokio::test]
async fn an_operation_it_does_not_know_of_a_major_it_speaks_is_answered_not_known() {
    let (status, sort, body) = asked(
        kit(),
        "POST",
        "/lemonfiber/subtitles.fetch/v1/unheard",
        Some(KEY),
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(sort, "application/problem+json");
    assert_eq!(
        serde_json::from_str::<wire::Refusal>(&body)
            .ok()
            .map(|refusal| refusal.kind),
        Some(wire::Kind::NotKnown),
        "{body}"
    );
}

/// An operation the adapter withholds is refused by the kit with why, whatever is asked and
/// without the adapter being asked; every other reaches it.
#[tokio::test]
async fn an_operation_the_adapter_withholds_is_refused_without_asking_it() {
    const WITHHOLDING: [Spoken; 1] = [fetch::speaking(0).without(&[Reasoned {
        operation: fetch::watch::OPERATION,
        why: "it watches nothing",
    }])];
    let withholding = Statement {
        speaks: &WITHHOLDING,
        ..statement()
    };
    let asked_of = Arc::new(std::sync::Mutex::new(Vec::new()));
    let told = Arc::clone(&asked_of);
    let served = Served::new(fetch::CAPABILITY, fetch::MAJOR, move |operation, _| {
        if let Ok(mut told) = told.lock() {
            told.push(operation);
        }
        Box::pin(async { Ok(wire::Answer::Json(b"true".to_vec())) })
    });
    let kit = Kit::new(KEY, withholding).serving(served);

    let (status, _, body) = asked(
        kit.clone(),
        "POST",
        "/lemonfiber/subtitles.fetch/v1/watch",
        Some(KEY),
    )
    .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        body,
        r#"{"type":"unsupported","detail":"it watches nothing","own_words":true}"#
    );

    let (status, _, _) = asked(
        kit,
        "POST",
        "/lemonfiber/subtitles.fetch/v1/watching",
        Some(KEY),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        asked_of.lock().map(|asked| asked.clone()).ok(),
        Some(vec!["watching".to_owned()])
    );
}

/// An operation newer than the minor the adapter declares is not known to whoever asks, though
/// the adapter would answer it, and the adapter is not asked; the minor alone lets it through.
#[tokio::test]
async fn an_operation_newer_than_the_minor_declared_is_not_known_though_the_adapter_answers_it() {
    const BEFORE: [Spoken; 1] = [media::serve::speaking(10)];
    const SINCE: [Spoken; 1] = [media::serve::speaking(11)];
    for (speaks, status, sort, body, reached) in [
        (
            &BEFORE,
            StatusCode::INTERNAL_SERVER_ERROR,
            "application/problem+json",
            r#"{"type":"not-known","detail":"sessions is not an operation this adapter knows","own_words":true}"#,
            false,
        ),
        (&SINCE, StatusCode::OK, "application/json", "[]", true),
    ] {
        let asked_of = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let told = Arc::clone(&asked_of);
        let served = Served::new(
            media::serve::CAPABILITY,
            media::serve::MAJOR,
            move |_, _| {
                told.store(true, std::sync::atomic::Ordering::Relaxed);
                Box::pin(async { Ok(wire::Answer::Json(b"[]".to_vec())) })
            },
        );
        let stated = Statement {
            speaks,
            ..statement()
        };

        let answer = asked(
            Kit::new(KEY, stated).serving(served),
            "POST",
            "/lemonfiber/media.serve/v1/sessions",
            Some(KEY),
        )
        .await;

        assert_eq!(answer, (status, sort.to_owned(), body.to_owned()));
        assert_eq!(asked_of.load(std::sync::atomic::Ordering::Relaxed), reached);
    }
}

#[tokio::test]
async fn the_adapter_says_what_it_is_and_whether_its_upstream_answers() {
    let (status, _, body) = asked(kit(), "GET", "/lemonfiber/adapter/v1/about", Some(KEY)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(serde_json::from_str::<About>(&body).ok(), Some(about()));
    let (_, _, ready) = asked(kit(), "GET", "/lemonfiber/adapter/v1/ready", Some(KEY)).await;
    assert_eq!(ready, "true");
    let down = kit().ready_when(Arc::new(|| Box::pin(async { false })));
    let (_, _, ready) = asked(down, "GET", "/lemonfiber/adapter/v1/ready", Some(KEY)).await;
    assert_eq!(ready, "false");
}

#[test]
fn the_key_is_read_from_where_the_core_wrote_it() {
    let dir = std::env::temp_dir().join(format!("adapter-kit-key-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(KEY_FILE), format!("{KEY}\n"));
    assert_eq!(key_in(&dir).ok().as_deref(), Some(KEY));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(key_in(&dir).is_err());
}

#[test]
fn the_upstreams_credential_is_read_afresh_from_where_the_core_wrote_it() {
    let dir = std::env::temp_dir().join(format!("adapter-kit-upstream-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    assert!(upstream_in(&dir).is_err());
    let _ = std::fs::write(
        dir.join(UPSTREAM_FILE),
        r#"{"username":"lemonfiber","password":"first"}"#,
    );
    let first = upstream_in(&dir).unwrap_or_default();
    assert_eq!(
        first.get("username").map(String::as_str),
        Some("lemonfiber")
    );
    assert_eq!(first.get("password").map(String::as_str), Some("first"));
    let _ = std::fs::write(dir.join(UPSTREAM_FILE), r#"{"password":"rotated"}"#);
    let rotated = upstream_in(&dir).unwrap_or_default();
    assert_eq!(rotated.get("password").map(String::as_str), Some("rotated"));
    let _ = std::fs::write(
        dir.join(UPSTREAM_FILE),
        r#"{"password":"secret-value","n":7}"#,
    );
    let refused = upstream_in(&dir).err();
    assert_eq!(
        refused.as_ref().map(std::io::Error::kind),
        Some(std::io::ErrorKind::InvalidData)
    );
    assert!(!refused
        .map(|err| err.to_string())
        .unwrap_or_default()
        .contains("secret-value"));
    let bulk = usize::try_from(UPSTREAM_MOST).unwrap_or(usize::MAX);
    let _ = std::fs::write(
        dir.join(UPSTREAM_FILE),
        format!(r#"{{"password":"{}"}}"#, "x".repeat(bulk)),
    );
    assert_eq!(
        upstream_in(&dir).err().map(|err| err.kind()),
        Some(std::io::ErrorKind::InvalidData)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn the_cores_client_asks_a_served_adapter_over_the_wire() {
    let Ok(listener) = tokio::net::TcpListener::bind("127.0.0.1:0").await else {
        unreachable!("a loopback port is always free to bind");
    };
    let at = listener
        .local_addr()
        .map(|address| address.to_string())
        .unwrap_or_default();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(serving(kit(), listener, async {
        let _ = stopped.await;
    }));
    let client = |key: &str| {
        fetch::Adapter(lemonfiber_contract::Contracted::new(
            Arc::new(lemonfiber_adapters::Web::new()),
            format!("http://{at}"),
            "subtitle-adapter",
            key,
            std::sync::Arc::new(lemonfiber_contract::Unwithheld(
                "a test reads what its adapter answers",
            )),
        ))
    };
    let about = client(KEY).0.about().await;
    let watching = client(KEY).watching(Kind::Tv).await;
    let refused = client("not-the-key").watching(Kind::Tv).await;
    let _ = stop.send(());
    assert!(matches!(server.await, Ok(Ok(()))));
    assert_eq!(watching.ok().map(|held| held.enabled), Some(false));
    assert_eq!(about.ok(), Some(super::tests::about()));
    assert!(matches!(refused, Err(Failure::Unauthorised { .. })));
}

#[tokio::test]
async fn an_address_is_served_until_the_process_ends_and_one_that_cannot_be_bound_is_said() {
    let served = tokio::spawn(serve(kit(), "127.0.0.1:0"));
    tokio::task::yield_now().await;
    assert!(!served.is_finished());
    served.abort();
    assert!(serve(kit(), "not an address").await.is_err());
}

#[tokio::test]
async fn what_is_in_force_once_the_upstream_restarts_is_answered_205_with_nothing_to_say() {
    let restarting = lemonfiber_contract::Served::new("media.serve", 1, |_, _| {
        Box::pin(async { Ok(lemonfiber_contract::wire::Answer::Reset) })
    });
    let (status, sort, body) = asked(
        Kit::new(KEY, statement()).serving(restarting),
        "POST",
        "/lemonfiber/media.serve/v1/serve_tls",
        Some(KEY),
    )
    .await;
    assert_eq!(
        (status, sort.as_str(), body.as_str()),
        (StatusCode::RESET_CONTENT, "", "")
    );
}

#[tokio::test]
async fn what_an_operation_never_does_is_refused_at_400_as_disallowed() {
    let refusing = lemonfiber_contract::Served::new("indexer.proxy", 1, |_, _| {
        Box::pin(async {
            Err(lemonfiber_contract::Refusal::from(&Failure::Disallowed {
                service: "a solver".to_owned(),
                detail: crate::guarding::own("a page inside the household"),
            }))
        })
    });
    let (status, sort, body) = asked(
        Kit::new(KEY, statement()).serving(refusing),
        "POST",
        "/lemonfiber/indexer.proxy/v1/solve",
        Some(KEY),
    )
    .await;
    assert_eq!(
        (status, sort.as_str(), body.as_str()),
        (
            StatusCode::BAD_REQUEST,
            "application/problem+json",
            r#"{"type":"disallowed","detail":"a page inside the household","own_words":true}"#
        )
    );
}

#[test]
fn a_secret_is_the_same_only_byte_for_byte_and_never_when_empty() {
    assert!(same_secret("abcdef", "abcdef"));
    assert!(!same_secret("abcdef", "abcdeg"));
    assert!(!same_secret("abcdef", "abcde"));
    assert!(!same_secret("abcdef", ""));
    assert!(!same_secret("", ""));
}

#[tokio::test]
async fn routes_handed_to_the_kit_are_answered_beside_its_own_under_their_own_terms() {
    let beside = axum::Router::new().route(
        "/beside/the-contract",
        axum::routing::get(|| async { StatusCode::NO_CONTENT }),
    );
    let answering = || kit().answering(beside.clone());
    let (status, _, _) = asked(answering(), "GET", "/beside/the-contract", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = asked(answering(), "GET", "/lemonfiber/adapter/v1/about", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _, _) = asked(
        answering(),
        "GET",
        "/lemonfiber/adapter/v1/about",
        Some(KEY),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}
