//! The HTTP adapter, driven against a fake server that speaks raw HTTP.
//!
//! The adapter's whole job is to turn a request into a real HTTP call and the
//! reply into a response, so what is replaced here is the service: a socket that
//! answers with exactly the bytes a test wants. That exercises the request
//! building, the header and body handling, status and body decoding, and the
//! unreachable path — the whole adapter, with no service running.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use lemonfiber_adapters::Web;
use lemonfiber_core::ports::http::{Http, Method, Request};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// What the fake server sends back.
#[derive(Clone)]
enum Reply {
    /// A complete response with this status and body.
    Whole(u16, &'static str),
    /// A response that promises more body than it sends, then closes — so the
    /// client cannot read the body it was told to expect.
    Truncated,
    /// An empty response that sets this cookie, so what a later request carries
    /// back can be looked at.
    Setting(&'static str),
    /// An empty response carrying one header whose value is text and one whose value
    /// is not, so what the reading does with each can be looked at.
    Unreadable,
    /// A response announcing a body of this many bytes, and sending none of it.
    Announcing(u64),
    /// A response announcing no length at all, sending this body and closing.
    Unannounced(&'static str),
    /// A redirect to this address.
    Redirecting(String),
    /// Nothing: the request is read and never answered.
    Silent,
}

/// A running fake server on localhost, and the request it captured.
struct Server {
    base: String,
    captured: Arc<Mutex<String>>,
    handle: tokio::task::JoinHandle<()>,
}

impl Server {
    /// The raw request the server received.
    fn request(&self) -> String {
        self.captured
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    /// Stop serving; tests end by calling this rather than by walking away.
    async fn stop(self) {
        self.handle.abort();
        let _ = self.handle.await;
    }
}

/// Bind a localhost server that answers one request with `reply`.
async fn serve(reply: Reply) -> Server {
    let captured = Arc::new(Mutex::new(String::new()));
    let listener = TcpListener::bind("127.0.0.1:0").await;
    match listener {
        Ok(listener) => {
            let port = listener.local_addr().map_or(0, |address| address.port());
            let recorder = Arc::clone(&captured);
            let handle = tokio::spawn(answer(listener, reply, recorder));
            Server {
                base: format!("http://127.0.0.1:{port}"),
                captured,
                handle,
            }
        }
        Err(_) => Server {
            base: "http://127.0.0.1:0".to_owned(),
            captured,
            handle: tokio::spawn(async {}),
        },
    }
}

/// Accept one connection, record the whole request, then send the reply.
async fn answer(listener: TcpListener, reply: Reply, captured: Arc<Mutex<String>>) {
    // Served in a loop rather than once, because proving a cookie comes back to the
    // origin that set it takes two requests to one server. A test that asks once is
    // unaffected: it reads what it captured and then stops the server.
    loop {
        served(&listener, reply.clone(), &captured).await;
    }
}

/// Accept one connection, record the whole request, then send the reply.
async fn served(listener: &TcpListener, reply: Reply, captured: &Arc<Mutex<String>>) {
    let Ok((mut socket, _)) = listener.accept().await else {
        return;
    };

    // Read until the client stops sending and waits for a reply: a short quiet
    // period is the signal the whole request — headers and any body — has arrived.
    let mut received = Vec::new();
    let mut buffer = vec![0u8; 8192];
    loop {
        match tokio::time::timeout(Duration::from_millis(250), socket.read(&mut buffer)).await {
            Ok(Ok(0) | Err(_)) | Err(_) => break,
            Ok(Ok(read)) => received.extend_from_slice(buffer.get(..read).unwrap_or_default()),
        }
    }
    if let (Ok(text), Ok(mut guard)) = (std::str::from_utf8(&received), captured.lock()) {
        text.clone_into(&mut guard);
    }

    if matches!(reply, Reply::Silent) {
        std::future::pending::<()>().await;
    }
    let bytes: Vec<u8> = match reply {
        Reply::Silent => Vec::new(),
        Reply::Whole(status, body) => format!(
            "HTTP/1.1 {status} X\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .into_bytes(),
        // Promise a hundred bytes, send five, then close.
        Reply::Truncated => b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nshort".to_vec(),
        Reply::Setting(cookie) => {
            format!("HTTP/1.1 200 X\r\nSet-Cookie: {cookie}\r\nContent-Length: 0\r\n\r\n")
                .into_bytes()
        }
        // Bytes no UTF-8 sequence may hold, written straight into a header value.
        // Permitted on the wire and sent in practice by anything that puts a name
        // from a non-UTF-8 locale into a header, which is why the reading has to
        // decide something about them rather than assume they cannot arrive.
        Reply::Unreadable => {
            let mut said =
                b"HTTP/1.1 200 X\r\nContent-Type: text/plain\r\nX-Served-By: \xff\xfe".to_vec();
            said.extend_from_slice(b"\r\nContent-Length: 0\r\n\r\n");
            said
        }
        Reply::Announcing(length) => {
            format!("HTTP/1.1 200 X\r\nContent-Length: {length}\r\n\r\n").into_bytes()
        }
        Reply::Unannounced(body) => {
            format!("HTTP/1.1 200 X\r\nConnection: close\r\n\r\n{body}").into_bytes()
        }
        Reply::Redirecting(location) => {
            format!("HTTP/1.1 302 X\r\nLocation: {location}\r\nContent-Length: 0\r\n\r\n")
                .into_bytes()
        }
    };
    let _ = socket.write_all(&bytes).await;
    let _ = socket.flush().await;
    let _ = socket.shutdown().await;
}

/// A URL on a port nothing is listening on: bound to learn a free port, then
/// dropped so a connection to it is refused.
async fn dead_url() -> String {
    let port = TcpListener::bind("127.0.0.1:0")
        .await
        .ok()
        .and_then(|listener| listener.local_addr().ok())
        .map_or(0, |address| address.port());
    format!("http://127.0.0.1:{port}")
}

/// A plain GET of a base, for the tests that care about headers rather than paths.
fn asking(base: &str) -> Request {
    Request {
        method: Method::Get,
        url: format!("{base}/api/v3/system/status"),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: None,
    }
}

#[tokio::test]
async fn a_get_returns_the_status_and_the_body() {
    let server = serve(Reply::Whole(200, "who am i")).await;
    let request = Request {
        method: Method::Get,
        url: format!("{}/api/v3/system/status", server.base),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: None,
    };
    let response = Web::default().send(&request).await;
    let sent = server.request();
    server.stop().await;

    let response = response.ok();
    assert_eq!(
        response.as_ref().map(|answer| answer.status),
        Some(200),
        "the status is read back"
    );
    assert_eq!(
        response.as_ref().map(|answer| answer.body.as_str()),
        Some("who am i")
    );
    assert!(
        sent.starts_with("GET "),
        "a GET was actually sent: {sent:?}"
    );
}

/// A header whose value is not text is dropped, and the one beside it is kept.
///
/// What a caller does with a header is hold it against something a manifest spelled
/// out, and a replacement character compared against a declared value is a mismatch
/// neither side can explain from what it can see. So it is left out — and the
/// readable header is asserted from the same answer, because "left out" has to be
/// the reading working rather than the reading having stopped at the first header it
/// could not make sense of.
#[tokio::test]
async fn a_header_whose_value_is_not_text_is_dropped_and_its_neighbour_is_kept() {
    let server = serve(Reply::Unreadable).await;
    let response = Web::new().send(&asking(&server.base)).await.ok();
    server.stop().await;

    assert_eq!(response.as_ref().map(|answer| answer.status), Some(200));
    assert_eq!(
        response
            .as_ref()
            .and_then(|answer| answer.header("content-type")),
        Some("text/plain"),
        "the readable header came back"
    );
    assert_eq!(
        response
            .as_ref()
            .and_then(|answer| answer.header("x-served-by")),
        None,
        "and the one that is not text was left out rather than mangled"
    );
}

#[tokio::test]
async fn a_post_carries_its_headers_and_body() {
    let server = serve(Reply::Whole(201, "")).await;
    let request = Request {
        method: Method::Post,
        url: format!("{}/api/v3/rootfolder", server.base),
        headers: vec![("X-Api-Key".to_owned(), "the-secret".to_owned())],
        body: Some(r#"{"path":"/data/media/tv"}"#.to_owned()),
        pinned: None,
        deadline: None,
    };
    let response = Web::new().send(&request).await;
    let sent = server.request();
    server.stop().await;

    assert_eq!(response.ok().map(|answer| answer.status), Some(201));
    assert!(sent.starts_with("POST "), "a POST was sent: {sent:?}");
    assert!(sent.contains("x-api-key: the-secret") || sent.contains("X-Api-Key: the-secret"));
    assert!(
        sent.contains(r#"{"path":"/data/media/tv"}"#),
        "the body was sent"
    );
}

#[tokio::test]
async fn a_put_carries_its_body_to_replace_a_resource() {
    let server = serve(Reply::Whole(200, "")).await;
    let request = Request {
        method: Method::Put,
        url: format!("{}/api/v1/qualityprofile/1", server.base),
        headers: vec![("X-Api-Key".to_owned(), "the-secret".to_owned())],
        body: Some(r#"{"id":1,"upgradeAllowed":true}"#.to_owned()),
        pinned: None,
        deadline: None,
    };
    let response = Web::new().send(&request).await;
    let sent = server.request();
    server.stop().await;

    assert_eq!(response.ok().map(|answer| answer.status), Some(200));
    assert!(sent.starts_with("PUT "), "a PUT was sent: {sent:?}");
    assert!(
        sent.contains(r#"{"id":1,"upgradeAllowed":true}"#),
        "the body was sent"
    );
}

#[tokio::test]
async fn a_refusal_is_a_response_rather_than_a_failure() {
    // A 401 is an answer: the credential was rejected, but the service was
    // reached. That distinction is the whole point of the port.
    let server = serve(Reply::Whole(401, "unauthorized")).await;
    let request = Request {
        method: Method::Get,
        url: format!("{}/api/v3/system/status", server.base),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: None,
    };
    let response = Web::new().send(&request).await;
    server.stop().await;

    let response = response.ok();
    assert_eq!(response.as_ref().map(|answer| answer.status), Some(401));
    assert_eq!(response.map(|answer| answer.is_success()), Some(false));
}

#[tokio::test]
async fn a_service_that_is_not_listening_is_unreachable() {
    let request = Request {
        method: Method::Get,
        url: format!("{}/api/v3/system/status", dead_url().await),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: None,
    };
    let outcome = Web::new().send(&request).await;
    assert_eq!(
        outcome
            .err()
            .map(|failure| (failure.connected, failure.timed_out)),
        Some((false, false)),
        "nothing answered, so it is unreachable, and no connection was ever made"
    );
}

/// A failed request as an operator would see it: the URL the failure keeps and the
/// transport's own reason, together, since a credential surfacing in either is the
/// same leak.
async fn shown_for(query: &str) -> String {
    let request = Request {
        method: Method::Get,
        url: format!("{}/api?{query}", dead_url().await),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: None,
    };
    let unreachable = Web::new().send(&request).await.err();
    assert!(
        unreachable.is_some(),
        "nothing answered, so it is unreachable"
    );
    unreachable
        .map(|failure| format!("{} {}", failure.url, failure.reason))
        .unwrap_or_default()
}

#[tokio::test]
async fn a_query_is_withheld_from_an_unreachable_whatever_its_parameters_are_called() {
    // An indexer authenticates by a parameter in the URL, not a header — and which
    // parameter that is belongs to whoever wrote the service. `apikey` was caught by
    // the accident of holding `KEY`; a Newznab-family `r=` and a session `sid=` carry
    // exactly the same credential and no name rule recognises either. So the whole
    // query is withheld, from the URL the failure keeps and from the reason read from
    // the transport error, which quotes the URL it failed on.
    //
    // Assembled rather than written out, and a placeholder rather than a plausible key:
    // a run that reads as one in this source is a secret scanner's finding for as long
    // as the commit exists.
    let key = ["the", "indexer", "key"].join("-");
    // Named beside each query, because the query itself carries the key: the name of
    // the parameter is the half of the case a reader of a failure needs, and the half
    // that is safe to copy into a CI log.
    for (carried_in, query) in [
        ("apikey", format!("t=search&apikey={key}")),
        ("r", format!("t=search&r={key}")),
        ("sid", format!("mode=queue&sid={key}")),
    ] {
        let rendered = shown_for(&query).await;
        assert!(
            !rendered.contains(&key),
            "{carried_in}: the key appears where the operator could see it"
        );
        assert!(
            rendered.contains("/api?"),
            "{carried_in}: the address and the fact of a query went with the key"
        );
    }
}

#[tokio::test]
async fn an_ordinary_query_goes_with_the_rest_and_the_address_is_what_is_left() {
    // The price, stated: a query holding nothing secret is withheld too, because
    // telling one from the other is the guess this deliberately does not make. What an
    // operator keeps is the scheme, host, port and path — which service, on which port,
    // at which endpoint — and that there was a query.
    let rendered = shown_for("t=search&limit=50&cat=5000").await;
    for parameter in ["t=search", "limit=50", "cat=5000"] {
        assert!(!rendered.contains(parameter), "{rendered:?}");
    }
    assert!(rendered.contains("127.0.0.1"), "{rendered:?}");
    assert!(rendered.contains("/api?"), "{rendered:?}");
}

#[tokio::test]
async fn a_body_that_does_not_arrive_is_unreachable() {
    // The server promises a body and closes without sending it. A truncated
    // answer is no answer: the port reports one response or none.
    let server = serve(Reply::Truncated).await;
    let request = Request {
        method: Method::Get,
        url: format!("{}/api/v3/system/status", server.base),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: None,
    };
    let outcome = Web::new().send(&request).await;
    server.stop().await;
    assert_eq!(
        outcome
            .err()
            .map(|failure| (failure.connected, failure.timed_out)),
        Some((true, false)),
        "a body that never arrives is unreachable, from a service that took the connection"
    );
}

/// The deadline a request carries, applied by the adapter.
const DEADLINE: Duration = Duration::from_secs(1);

#[tokio::test]
async fn an_answer_past_the_deadline_is_unreachable_from_a_service_that_took_the_call() {
    let server = serve(Reply::Silent).await;
    let request = Request {
        deadline: Some(DEADLINE),
        ..asking(&server.base)
    };
    let started = std::time::Instant::now();
    let outcome = Web::new().send(&request).await;
    let waited = started.elapsed();
    server.stop().await;
    assert_eq!(
        outcome
            .err()
            .map(|failure| (failure.connected, failure.timed_out)),
        Some((true, true))
    );
    assert!(waited >= DEADLINE, "{waited:?}");
    assert!(waited < DEADLINE * 5, "{waited:?}");
}

#[tokio::test]
async fn an_answer_within_the_deadline_is_read() {
    let server = serve(Reply::Whole(200, "in time")).await;
    let request = Request {
        deadline: Some(Duration::from_secs(60)),
        ..asking(&server.base)
    };
    let outcome = Web::new().send(&request).await;
    server.stop().await;
    assert_eq!(
        outcome.ok().map(|answer| answer.body),
        Some("in time".to_owned())
    );
}

#[tokio::test]
async fn a_connection_not_made_within_the_deadline_is_reported_as_never_made() {
    let request = Request {
        deadline: Some(Duration::from_millis(400)),
        ..asking("http://192.0.2.1")
    };
    let outcome = Web::new().send(&request).await;
    assert_eq!(
        outcome
            .err()
            .map(|failure| (failure.connected, failure.timed_out)),
        Some((false, true))
    );
}

/// The whole reason this adapter does not use the default cookie store.
///
/// Every service in this stack is a different port on one address, and cookies are
/// scoped to a host rather than to a port — so a specification-correct store hands
/// the download client's session to every other service on the machine. These are
/// somebody else's container images, and a credential that reaches them is a
/// credential outside this product's control.
#[tokio::test]
async fn a_cookie_set_by_one_service_is_never_sent_to_another() {
    let client = Web::new();
    let downloads = serve(Reply::Setting("SID=a-session-token; path=/")).await;
    let indexer = serve(Reply::Whole(200, "{}")).await;

    let _ = client.send(&asking(&downloads.base)).await;
    let _ = client.send(&asking(&indexer.base)).await;

    let asked = indexer.request();
    assert!(
        !asked.contains("a-session-token"),
        "the other service was handed the session"
    );
    assert!(
        !asked.to_lowercase().contains("cookie:"),
        "the other service was sent a cookie header at all"
    );

    downloads.stop().await;
    indexer.stop().await;
}

/// And the half that has to keep working: the bundled torrent client authenticates by a
/// cookie set at login and expected on the calls after it, so the origin that set one gets
/// it back. A store that leaked nothing and remembered nothing would be no store.
#[tokio::test]
async fn a_cookie_comes_back_to_the_service_that_set_it() {
    let client = Web::new();
    let downloads = serve(Reply::Setting("SID=a-session-token; path=/")).await;

    let _ = client.send(&asking(&downloads.base)).await;
    let _ = client.send(&asking(&downloads.base)).await;

    let asked = downloads.request();
    assert!(
        asked.contains("SID=a-session-token"),
        "the session did not come back to the service that issued it: {asked}"
    );

    downloads.stop().await;
}

/// A removal is sent as a removal, and carries no body.
///
/// The one method this product uses to take something away: an invitation nobody
/// claimed. It is sent over the same seam as the rest rather than through anything
/// of its own, which is what this holds — a request built with it must arrive as a
/// `DELETE` and not as a POST to some path that means the same thing.
#[tokio::test]
async fn a_removal_is_sent_as_a_removal() {
    let server = serve(Reply::Whole(204, "")).await;
    let request = Request {
        method: Method::Delete,
        url: format!("{}/Users/ec5f5785a6f4416a9c993800ef463226", server.base),
        headers: vec![("X-Api-Key".to_owned(), "the-secret".to_owned())],
        body: None,
        pinned: None,
        deadline: None,
    };
    let response = Web::new().send(&request).await;
    let sent = server.request();
    server.stop().await;

    assert_eq!(response.ok().map(|answer| answer.status), Some(204));
    assert!(sent.starts_with("DELETE "), "a DELETE was sent: {sent:?}");
}

/// An answer within the limit is read whole; one announcing more than the limit is
/// refused before a byte of it is read, and one that announces nothing is refused as
/// soon as it passes the limit — so no service can make this process hold an answer
/// without end.
#[tokio::test]
async fn an_answer_past_the_limit_is_refused_rather_than_held() {
    let within = serve(Reply::Whole(200, "short")).await;
    let read = Web::new().limited(16).send(&asking(&within.base)).await;
    within.stop().await;
    assert_eq!(
        read.map(|response| response.body).ok().as_deref(),
        Some("short")
    );

    let announcing = serve(Reply::Announcing(1_000_000)).await;
    let refused = Web::new().limited(16).send(&asking(&announcing.base)).await;
    announcing.stop().await;
    assert!(
        refused
            .as_ref()
            .is_err_and(|failure| failure.reason.contains("larger than 16 bytes")),
        "{refused:?}"
    );

    let unannounced = serve(Reply::Unannounced("a body a good deal longer than sixteen")).await;
    let refused = Web::new()
        .limited(16)
        .send(&asking(&unannounced.base))
        .await;
    unannounced.stop().await;
    assert!(
        refused
            .as_ref()
            .is_err_and(|failure| failure.reason.contains("larger than 16 bytes")),
        "{refused:?}"
    );
}

/// A fetch holds what fits, and nothing of an answer that announces or sends more than
/// it may hold, whichever of the caller's and the client's limits is lower.
#[tokio::test]
async fn a_fetch_holds_what_fits_and_nothing_past_the_lower_limit() {
    let within = serve(Reply::Whole(200, "short")).await;
    let read = Web::new()
        .limited(16)
        .fetch(&asking(&within.base), 64)
        .await;
    within.stop().await;
    assert_eq!(
        read.ok().and_then(|fetched| fetched.bytes),
        Some(b"short".to_vec())
    );

    let announcing = serve(Reply::Announcing(1_000_000)).await;
    let held = Web::new().fetch(&asking(&announcing.base), 16).await;
    announcing.stop().await;
    assert_eq!(
        held.map(|fetched| (fetched.status, fetched.bytes)),
        Ok((200, None))
    );

    let unannounced = serve(Reply::Unannounced("a body a good deal longer than sixteen")).await;
    let held = Web::new()
        .fetch(&asking(&unannounced.base), 1024)
        .await
        .map(|fetched| fetched.bytes.map(|bytes| bytes.len()));
    let clipped = Web::new()
        .limited(16)
        .fetch(&asking(&unannounced.base), 1024)
        .await;
    unannounced.stop().await;
    assert_eq!(held, Ok(Some(38)));
    assert_eq!(clipped.map(|fetched| fetched.bytes), Ok(None));
}

/// A change to part of a resource is sent as one, with its body.
#[tokio::test]
async fn a_change_to_part_of_a_resource_is_sent_as_a_patch() {
    let server = serve(Reply::Whole(200, "")).await;
    let request = Request {
        method: Method::Patch,
        body: Some("{\"name\":\"Comics\"}".to_owned()),
        ..asking(&server.base)
    };
    let response = Web::new().send(&request).await;
    let sent = server.request();
    server.stop().await;

    assert_eq!(response.ok().map(|answer| answer.status), Some(200));
    assert!(sent.starts_with("PATCH "), "a PATCH was sent: {sent:?}");
    assert!(
        sent.contains("{\"name\":\"Comics\"}"),
        "with its body: {sent:?}"
    );
}

/// A request held to checked addresses connects to them for the name it carries, and
/// asks no resolver: the name here stands for nothing anywhere.
#[tokio::test]
async fn a_request_held_to_checked_addresses_connects_to_them_alone() {
    let server = serve(Reply::Whole(200, "held")).await;
    let port = server
        .base
        .rsplit(':')
        .next()
        .unwrap_or_default()
        .to_owned();
    let named = format!("http://pinned.invalid:{port}");
    let held = Request {
        pinned: Some(vec![std::net::IpAddr::from([127, 0, 0, 1])]),
        ..asking(&named)
    };
    let response = Web::new().send(&held).await;
    let sent = server.request();
    server.stop().await;

    assert_eq!(
        response.ok().map(|answer| answer.body),
        Some("held".to_owned())
    );
    assert!(
        sent.to_ascii_lowercase()
            .contains(&format!("host: pinned.invalid:{port}")),
        "the name is the one asked for: {sent:?}"
    );

    // Unheld, the same name is the resolver's to answer, and it answers nothing.
    let unheld = Web::new().send(&asking(&named)).await;
    assert!(unheld.is_err());
}

/// A request held to no address is not sent: handing the name back to a resolver would
/// undo the check the addresses came from.
#[tokio::test]
async fn a_request_held_to_no_address_is_not_sent() {
    let server = serve(Reply::Whole(200, "")).await;
    let held = Request {
        pinned: Some(Vec::new()),
        ..asking(&server.base)
    };
    let response = Web::new().send(&held).await;
    let sent = server.request();
    server.stop().await;

    assert!(
        response
            .err()
            .is_some_and(|refused| refused.reason.contains("nothing was asked")),
    );
    assert!(sent.is_empty(), "nothing reached the server: {sent:?}");
}

/// A call held to checked addresses follows no redirect: the hop is an answer, and the
/// address it names is never asked.
#[tokio::test]
async fn a_request_held_to_checked_addresses_follows_no_redirect() {
    let elsewhere = serve(Reply::Whole(200, "elsewhere")).await;
    let server = serve(Reply::Redirecting(format!("{}/taken", elsewhere.base))).await;
    let port = server
        .base
        .rsplit(':')
        .next()
        .unwrap_or_default()
        .to_owned();
    let held = Request {
        pinned: Some(vec![std::net::IpAddr::from([127, 0, 0, 1])]),
        ..asking(&format!("http://pinned.invalid:{port}"))
    };
    let response = Web::new().send(&held).await;
    let reached = elsewhere.request();
    server.stop().await;
    elsewhere.stop().await;

    assert_eq!(response.ok().map(|answer| answer.status), Some(302));
    assert!(reached.is_empty(), "the hop was followed: {reached:?}");
}

/// Octets are sent as the body, in place of any text the request holds.
#[tokio::test]
async fn octets_are_sent_as_the_body() {
    let server = serve(Reply::Whole(201, "")).await;
    let mut request = asking(&server.base);
    request.method = Method::Post;
    let response = Web::new()
        .send_octets(&request, b"sealed-octets")
        .await
        .ok();
    let sent = server.request();
    server.stop().await;

    assert_eq!(response.map(|answer| answer.status), Some(201));
    assert!(sent.starts_with("POST "), "{sent:?}");
    assert!(sent.ends_with("sealed-octets"), "{sent:?}");
}
