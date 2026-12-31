use std::sync::Arc;

use lemonfiber_ports::http::{Http as _, Method, Request, Sessions};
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
