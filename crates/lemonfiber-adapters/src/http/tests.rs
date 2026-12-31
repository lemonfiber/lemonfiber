use std::sync::Arc;
use std::time::Duration;

use lemonfiber_ports::http::{Fetched, Http, Method, Request, Sessions, Unreachable};
use reqwest::cookie::CookieStore;
use reqwest::header::HeaderValue;
use reqwest::Url;

use super::{Fresh, PerOrigin, Web};

#[test]
fn each_session_opens_a_client_of_its_own() {
    assert!(!Arc::ptr_eq(&Fresh.opened(), &Fresh.opened()));
}

#[test]
fn an_origin_that_set_two_cookies_is_sent_both_and_another_port_is_sent_neither() {
    let jar = PerOrigin::default();
    let signed_in = [
        HeaderValue::from_static("SID=signed-in; Path=/"),
        HeaderValue::from_static("lang=en"),
    ];
    if let Ok(login) = Url::parse("http://127.0.0.1:8080/login") {
        jar.set_cookies(&mut signed_in.iter(), &login);
    }
    let returned = |at: &str| Url::parse(at).ok().and_then(|at| jar.cookies(&at));
    assert_eq!(
        returned("http://127.0.0.1:8080/queue"),
        Some(HeaderValue::from_static("SID=signed-in; lang=en"))
    );
    assert_eq!(returned("http://127.0.0.1:9090/queue"), None);
}

#[test]
fn the_cookies_held_never_reach_what_is_debugged() {
    let jar = PerOrigin::default();
    let signed_in = [HeaderValue::from_static("SID=cookie-secret; Path=/")];
    if let Ok(login) = Url::parse("http://127.0.0.1:8080/login") {
        jar.set_cookies(&mut signed_in.iter(), &login);
    }
    let said = format!("{jar:?}");
    assert!(said.starts_with("PerOrigin") && !said.contains("secret"));
}

fn asking(url: String) -> Request {
    Request {
        method: Method::Get,
        url,
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: Some(Duration::from_secs(10)),
    }
}

/// Answers with the cookies it was sent, and sets one.
fn cookies_back() -> axum::Router {
    axum::Router::new().fallback(|headers: axum::http::HeaderMap| async move {
        let sent = headers
            .get("cookie")
            .and_then(|sent| sent.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        ([("set-cookie", "SID=signed-in; Path=/")], sent)
    })
}

#[tokio::test]
async fn a_request_sent_apart_carries_no_session_and_leaves_none() {
    let Ok(listener) = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await else {
        return;
    };
    let Ok(at) = listener.local_addr() else {
        return;
    };
    tokio::spawn(async move { axum::serve(listener, cookies_back()).await });
    let web = Web::new();
    let request = asking(format!("http://{at}/"));
    let said = |fetched: Result<Fetched, Unreachable>| fetched.ok().and_then(|one| one.bytes);

    assert_eq!(
        said(web.fetch_apart(&request, None, 64).await),
        Some(Vec::new())
    );
    assert_eq!(said(web.fetch(&request, 64).await), Some(Vec::new()));
    assert_eq!(
        said(web.fetch(&request, 64).await),
        Some(b"SID=signed-in".to_vec())
    );
    assert_eq!(
        said(web.fetch_apart(&request, None, 64).await),
        Some(Vec::new())
    );
}

#[tokio::test]
async fn a_request_held_to_a_certificate_is_answered_by_that_one_alone() {
    let Some(served) = lemonfiber_pinned::fake::tls(cookies_back()) else {
        return;
    };
    let web = Web::new();
    let request = asking(served.base.as_url().to_string());

    let held = web.fetch_apart(&request, Some(&served.pin), 64).await;
    assert_eq!(held.map(|fetched| fetched.status), Ok(200));
    for other in [Some("0".repeat(64)), None] {
        let refused = web.fetch_apart(&request, other.as_deref(), 64).await;
        assert!(refused.is_err(), "{other:?}: {refused:?}");
    }
}

/// A certificate is judged by the public roots alone: one whose root this machine was told to
/// trust is refused, because nobody else in the house trusts it.
#[tokio::test]
async fn a_root_this_machine_was_told_to_trust_opens_nothing() {
    use base64::Engine as _;
    let Some(served) = lemonfiber_pinned::fake::tls(axum::Router::new()) else {
        unreachable!("a server on loopback can be started")
    };
    let trusted = lemonfiber_fixtures::scratch::Scratch::new("a-private-root");
    let root = trusted.join("root.pem");
    let encoded = base64::engine::general_purpose::STANDARD.encode(&served.certificate);
    let pem = format!("-----BEGIN CERTIFICATE-----\n{encoded}\n-----END CERTIFICATE-----\n");
    assert!(std::fs::write(&root, pem).is_ok());
    std::env::set_var("SSL_CERT_FILE", &root);
    let request = Request {
        method: Method::Get,
        url: served.base.to_string(),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: None,
    };
    let within = std::time::Duration::from_secs(5);

    let answered = Web::new().send(&request).await;

    assert!(
        lemonfiber_pinned::presents(&served.base, &served.pin, within).await,
        "the server answers nobody, so this proves nothing"
    );
    assert!(answered.is_err());
}
