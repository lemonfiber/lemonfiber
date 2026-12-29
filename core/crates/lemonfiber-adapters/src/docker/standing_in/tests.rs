use std::sync::Arc;

use lemonfiber_ports::serving::{Body, Host, Hosts, Said, StandIn, Tls};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

use super::{accepting, answer, answering, filled, host_of, response, Heard};
use crate::AFTER_A_FAILED_ACCEPT;

mod kept;

const VERSION: &str = r#"{"version":"4.5.1"}"#;

const OTHER: &str = r#"{"other":true}"#;

fn a_host() -> Host {
    Host {
        headers: vec![("X-Application-Version".to_owned(), "4.5.1".to_owned())],
        answers: vec![
            Said {
                query: Some(("mode".to_owned(), "version".to_owned())),
                ..Said::json("GET", "/api", VERSION.to_owned())
            },
            Said::empty("POST", "/Auth/Keys"),
        ],
    }
}

fn a_stand_in() -> StandIn {
    StandIn {
        port: 8080,
        tls: None,
        hosts: Hosts::Any(a_host()),
    }
}

/// `api.example.org` answering as [`a_host`] and `update.example.org` answering only
/// [`OTHER`] at the same path, both on one port.
fn two_hosts(tls: Option<Tls>) -> StandIn {
    StandIn {
        port: 0,
        tls,
        hosts: Hosts::Named(vec![
            ("api.example.org".to_owned(), a_host()),
            (
                "update.example.org".to_owned(),
                Host {
                    headers: Vec::new(),
                    answers: vec![Said::json("GET", "/api", OTHER.to_owned())],
                },
            ),
        ]),
    }
}

/// A stand-in answering `stand_in` on a port of the loopback interface, over TLS where
/// `tls` is given, and where it answers.
async fn served(
    stand_in: StandIn,
    tls: Option<&Tls>,
) -> Option<(tokio::task::JoinHandle<()>, std::net::SocketAddr)> {
    let acceptor = tls.map(accepting).transpose().ok()?;
    let listener = TcpListener::bind("127.0.0.1:0").await.ok()?;
    let at = listener.local_addr().ok()?;
    let accepted = futures_util::stream::unfold(listener, |listener| async move {
        Some((listener.accept().await.map(|(stream, _)| stream), listener))
    });
    Some((
        tokio::spawn(answering(
            Box::pin(accepted),
            Arc::new(stand_in),
            acceptor,
            Arc::default(),
        )),
        at,
    ))
}

/// What `asked`, written in the clear to `at`, is answered.
async fn asked_in_the_clear(at: std::net::SocketAddr, asked: &[u8]) -> String {
    let mut said = String::new();
    if let Ok(mut plain) = TcpStream::connect(at).await {
        let _ = plain.write_all(asked).await;
        let _ = plain.read_to_string(&mut said).await;
    }
    said
}

#[test]
fn what_was_given_is_answered_by_its_method_path_and_parameter_and_nothing_else_is() {
    let host = a_host();
    let said = |method: &str, path: &str, query: &str| {
        answer(&host, method, path, query).map(|said| {
            (
                said.status,
                said.body.as_ref().map(|body| body.written().to_owned()),
            )
        })
    };
    let version = Some((200, Some(VERSION.to_owned())));

    assert_eq!(
        said("GET", "/api", "apikey=k&mode=version&output=json"),
        version
    );
    assert_eq!(said("GET", "/API", "mode=version"), version);
    assert_eq!(said("GET", "/api", "verbose&mode=version"), version);
    assert_eq!(said("POST", "/api", "mode=version"), None);
    assert_eq!(said("GET", "/api", "mode=shutdown"), None);
    assert_eq!(said("GET", "/api", ""), None);
    assert_eq!(said("GET", "/api", "modes=version"), None);
    assert_eq!(said("GET", "/other", "mode=version"), None);
    assert_eq!(
        said("POST", "/auth/keys", "App=conformance"),
        Some((204, None))
    );
}

#[test]
fn an_answer_carries_every_header_given_and_a_body_only_where_it_has_one() {
    let host = a_host();

    assert_eq!(
        response(&host, "GET", "/api", "mode=version", &Heard::new()),
        format!(
            "HTTP/1.1 200 \r\nX-Application-Version: 4.5.1\r\nContent-Type: application/json\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{VERSION}",
            VERSION.len()
        )
    );
    assert_eq!(
        response(&host, "POST", "/Auth/Keys", "", &Heard::new()),
        "HTTP/1.1 204 \r\nX-Application-Version: 4.5.1\r\nConnection: close\r\n\r\n"
    );
}

#[test]
fn a_stand_in_naming_what_its_bodies_are_says_so_once() {
    let host = Host {
        headers: vec![("content-type".to_owned(), "application/xml".to_owned())],
        ..a_host()
    };

    let said = response(&host, "GET", "/api", "mode=version", &Heard::new());

    assert_eq!(
        said.to_ascii_lowercase().matches("content-type:").count(),
        1,
        "{said}"
    );
    assert!(said.contains("content-type: application/xml\r\n"), "{said}");
}

#[test]
fn text_is_answered_as_it_is_written_under_the_type_its_host_names_and_never_filled() {
    let xml = "<records q=\"{query:term}\"><record/></records>";
    let host = Host {
        headers: vec![("Content-Type".to_owned(), "application/xml".to_owned())],
        answers: vec![Said {
            body: Some(Body::Text(xml.to_owned())),
            ..Said::json("GET", "/sru", String::new())
        }],
    };
    let heard = Heard::from([("term".to_owned(), "dune".to_owned())]);

    assert_eq!(
        response(&host, "GET", "/sru", "", &heard),
        format!(
            "HTTP/1.1 200 \r\nContent-Type: application/xml\r\nContent-Length: {}\r\n\
             Connection: close\r\n\r\n{xml}",
            xml.len()
        )
    );
}

#[test]
fn text_from_a_host_naming_no_type_is_not_called_json() {
    let host = Host {
        headers: Vec::new(),
        answers: vec![Said {
            body: Some(Body::Text("plain".to_owned())),
            ..Said::json("GET", "/", String::new())
        }],
    };

    let said = response(&host, "GET", "/", "", &Heard::new());

    assert!(
        !said.to_ascii_lowercase().contains("content-type"),
        "{said}"
    );
}

#[test]
fn a_body_takes_what_a_request_said_earlier_written_as_json_and_nothing_where_none_did() {
    let heard = Heard::from([
        ("App".to_owned(), "conformance".to_owned()),
        ("odd".to_owned(), "a\"b".to_owned()),
        ("quoted".to_owned(), "\"a\"".to_owned()),
    ]);

    assert_eq!(
        filled(
            r#"{"AppName":"{query:App}","Other":"{query:Unheard}"}"#,
            &heard
        ),
        r#"{"AppName":"conformance","Other":""}"#
    );
    assert_eq!(filled(r#"["{query:odd}"]"#, &heard), r#"["a\"b"]"#);
    assert_eq!(filled(r#"["{query:quoted}"]"#, &heard), r#"["\"a\""]"#);
    assert_eq!(filled(r#"["{query:App"]"#, &heard), r#"["{query:App"]"#);
}

#[tokio::test(start_paused = true)]
async fn a_connection_that_could_not_be_taken_is_waited_past_and_the_next_one_answered() {
    let listener = TcpListener::bind("127.0.0.1:0").await.ok();
    let at = listener.as_ref().and_then(|held| held.local_addr().ok());
    let (client, taken) = tokio::join!(async { TcpStream::connect(at?).await.ok() }, async {
        listener?.accept().await.ok()
    });
    let failed = Err(std::io::Error::other("no descriptors left"));
    let next = taken
        .map(|(stream, _)| stream)
        .ok_or_else(|| std::io::Error::other("nothing was taken"));
    let started = tokio::time::Instant::now();

    answering(
        Box::pin(tokio_stream::iter([failed, next])),
        Arc::new(a_stand_in()),
        None,
        Arc::default(),
    )
    .await;
    let waited = started.elapsed();
    let mut said = String::new();
    if let Some(mut client) = client {
        let _ = client
            .write_all(b"GET /api?mode=version HTTP/1.1\r\nHost: conformance-download\r\n\r\n")
            .await;
        let _ = client.read_to_string(&mut said).await;
    }

    assert_eq!(waited, AFTER_A_FAILED_ACCEPT);
    assert!(said.starts_with("HTTP/1.1 200 \r\n"), "{said}");
    assert!(said.ends_with(r#"{"version":"4.5.1"}"#), "{said}");
}

/// A certificate made out to each of `names`, signed by its own key.
fn certified_for(names: &[&str]) -> Option<Tls> {
    let made = rcgen::generate_simple_self_signed(
        names
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>(),
    )
    .ok()?;
    Some(Tls {
        certificate: made.cert.der().to_vec(),
        key: made.signing_key.serialize_der(),
    })
}

/// A certificate made out to `api.example.org` alone, signed by its own key.
fn certified() -> Option<Tls> {
    certified_for(&["api.example.org"])
}

/// What a client trusting `tls` alone and asking `api.example.org` over it at `at` is
/// answered, or nothing where the exchange does not complete.
async fn asked_over_tls(at: std::net::SocketAddr, tls: &Tls) -> Option<String> {
    asked_over_tls_for(at, tls, "api.example.org").await
}

/// What a client trusting `tls` alone and opening its connection for `host` at `at` is
/// answered, or nothing where the exchange does not complete.
async fn asked_over_tls_for(at: std::net::SocketAddr, tls: &Tls, host: &str) -> Option<String> {
    let mut roots = rustls::RootCertStore::empty();
    roots
        .add(rustls_pki_types::CertificateDer::from(
            tls.certificate.clone(),
        ))
        .ok()?;
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .ok()?
    .with_root_certificates(roots)
    .with_no_client_auth();
    let stream = TcpStream::connect(at).await.ok()?;
    let name = rustls_pki_types::ServerName::try_from(host.to_owned()).ok()?;
    let mut stream = tokio_rustls::TlsConnector::from(Arc::new(config))
        .connect(name, stream)
        .await
        .ok()?;
    stream
        .write_all(b"GET /api?mode=version HTTP/1.1\r\nHost: api.example.org\r\n\r\n")
        .await
        .ok()?;
    let mut said = String::new();
    let _ = stream.read_to_string(&mut said).await;
    Some(said)
}

#[tokio::test]
async fn a_stand_in_given_a_certificate_answers_over_tls_under_it_and_nothing_in_the_clear() {
    let Some(tls) = certified() else {
        return;
    };
    let acceptor = accepting(&tls);
    assert!(acceptor.is_ok());
    let listener = TcpListener::bind("127.0.0.1:0").await.ok();
    let at = listener.as_ref().and_then(|held| held.local_addr().ok());
    let Some((listener, at)) = listener.zip(at) else {
        return;
    };
    let accepted = futures_util::stream::unfold(listener, |listener| async move {
        Some((listener.accept().await.map(|(stream, _)| stream), listener))
    });
    let task = tokio::spawn(answering(
        Box::pin(accepted),
        Arc::new(a_stand_in()),
        acceptor.ok(),
        Arc::default(),
    ));

    let said = asked_over_tls(at, &tls).await.unwrap_or_default();
    let mut clear = String::new();
    if let Ok(mut plain) = TcpStream::connect(at).await {
        let _ = plain
            .write_all(b"GET /api?mode=version HTTP/1.1\r\nHost: api.example.org\r\n\r\n")
            .await;
        let _ = plain.read_to_string(&mut clear).await;
    }
    task.abort();

    assert!(said.starts_with("HTTP/1.1 200 \r\n"), "{said}");
    assert!(said.ends_with(VERSION), "{said}");
    assert!(!clear.contains("HTTP/1.1"), "{clear}");
}

#[test]
fn a_certificate_that_will_not_serve_is_refused() {
    let refused = accepting(&Tls {
        certificate: b"no certificate".to_vec(),
        key: b"no key".to_vec(),
    });

    assert!(refused.is_err_and(|unran| unran.to_string().contains("would not serve")),);
}

#[tokio::test]
async fn hosts_sharing_a_port_over_tls_are_each_answered_by_the_name_the_connection_opens_for() {
    let Some(tls) = certified_for(&["api.example.org", "update.example.org", "else.example.org"])
    else {
        return;
    };
    let Some((task, at)) = served(two_hosts(Some(tls.clone())), Some(&tls)).await else {
        return;
    };

    let api = asked_over_tls_for(at, &tls, "api.example.org").await;
    let update = asked_over_tls_for(at, &tls, "UPDATE.example.org").await;
    let other = asked_over_tls_for(at, &tls, "else.example.org").await;
    task.abort();

    let api = api.unwrap_or_default();
    let update = update.unwrap_or_default();
    assert!(api.ends_with(VERSION), "{api}");
    assert!(api.contains("X-Application-Version: 4.5.1\r\n"), "{api}");
    assert!(update.ends_with(OTHER), "{update}");
    assert!(!update.contains("X-Application-Version"), "{update}");
    assert_eq!(other.unwrap_or_default(), "");
}

#[tokio::test]
async fn hosts_sharing_a_port_in_the_clear_are_each_answered_by_the_host_a_request_names() {
    let Some((task, at)) = served(two_hosts(None), None).await else {
        return;
    };

    let api = asked_in_the_clear(
        at,
        b"GET /api?mode=version HTTP/1.1\r\nAccept: */*\r\nHost: api.example.org:80\r\n\r\n",
    )
    .await;
    let update = asked_in_the_clear(
        at,
        b"GET /api?mode=version HTTP/1.1\r\nhost: Update.Example.org\r\n\r\n",
    )
    .await;
    let other = asked_in_the_clear(
        at,
        b"GET /api?mode=version HTTP/1.1\r\nHost: else.example.org\r\n\r\n",
    )
    .await;
    let unnamed = asked_in_the_clear(at, b"GET /api?mode=version HTTP/1.1\r\n\r\n").await;
    task.abort();

    assert!(api.ends_with(VERSION), "{api}");
    assert!(update.ends_with(OTHER), "{update}");
    assert_eq!(other, "");
    assert_eq!(unnamed, "");
}

#[tokio::test]
async fn what_one_host_heard_fills_its_own_answers_and_not_another_hosts() {
    let echoing = |name: &str| {
        (
            name.to_owned(),
            Host {
                headers: Vec::new(),
                answers: vec![Said::json("GET", "/said", r#"["{query:App}"]"#.to_owned())],
            },
        )
    };
    let stand_in = StandIn {
        port: 0,
        tls: None,
        hosts: Hosts::Named(vec![
            echoing("api.example.org"),
            echoing("update.example.org"),
        ]),
    };
    let Some((task, at)) = served(stand_in, None).await else {
        return;
    };

    let _ = asked_in_the_clear(
        at,
        b"GET /said?App=heard HTTP/1.1\r\nHost: api.example.org\r\n\r\n",
    )
    .await;
    let api = asked_in_the_clear(at, b"GET /said HTTP/1.1\r\nHost: api.example.org\r\n\r\n").await;
    let update = asked_in_the_clear(
        at,
        b"GET /said HTTP/1.1\r\nHost: update.example.org\r\n\r\n",
    )
    .await;
    task.abort();

    assert!(api.ends_with(r#"["heard"]"#), "{api}");
    assert!(update.ends_with(r#"[""]"#), "{update}");
}

#[test]
fn the_host_a_request_names_is_read_from_its_host_header_alone_without_its_port() {
    assert_eq!(
        host_of(b"Host: api.example.org\r\n"),
        Some("api.example.org".to_owned())
    );
    assert_eq!(
        host_of(b"HOST:api.example.org:8080\r\n"),
        Some("api.example.org".to_owned())
    );
    assert_eq!(
        host_of(b"Host: api.example.org:\r\n"),
        Some("api.example.org:".to_owned())
    );
    assert_eq!(host_of(b"X-Host: api.example.org\r\n"), None);
    assert_eq!(host_of(b"no header here\r\n"), None);
}

#[test]
fn a_stand_in_naming_its_hosts_answers_none_for_a_name_it_does_not_hold_or_no_name() {
    let stand_in = two_hosts(None);

    assert_eq!(stand_in.answering(Some("API.example.org")), Some(&a_host()));
    assert_eq!(stand_in.answering(Some("else.example.org")), None);
    assert_eq!(stand_in.answering(None), None);
    assert_eq!(a_stand_in().answering(None), Some(&a_host()));
    assert_eq!(a_stand_in().answering(Some("anything")), Some(&a_host()));
}
