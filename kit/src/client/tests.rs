use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::{Http, Method, Request, Response, Unreachable};
use lemonfiber_ports::media::Kind;
use lemonfiber_ports::service::Failure;

use super::{item_type, moment, Server, ADAPTER_DEVICE, PUBLIC_INFO, SIGN_IN};
use crate::credential::{Credential, Holding};
use crate::testing::{administrator, header, server, Spoken, BASE, SIGNED_IN, SIGNED_IN_AGAIN};

struct Nothing;

impl Holding for Nothing {
    fn credential(&self) -> Result<Credential, String> {
        Err("nothing written".to_owned())
    }
}

#[tokio::test]
async fn the_server_answers_where_its_public_information_says_so_in_its_dialect() {
    let up = Fake::in_turn(vec![Answer::reply(200, "up")]);
    assert!(server(&up).answers().await);
    assert_eq!(
        up.requests()
            .iter()
            .map(|asked| asked.url.clone())
            .collect::<Vec<_>>(),
        [format!("{BASE}{PUBLIC_INFO}")]
    );
    for answer in [
        Answer::reply(200, "starting"),
        Answer::reply(503, "up"),
        Answer::unreached("refused"),
    ] {
        assert!(!server(&Fake::in_turn(vec![answer])).answers().await);
    }
}

#[test]
fn a_request_declares_its_body_as_json_and_a_bodiless_one_declares_nothing() {
    let fake = Fake::silent();
    let with = server(&fake).request(Method::Post, "/Items", Some("{}".to_owned()));
    assert_eq!(with.url, format!("{BASE}/Items"));
    assert_eq!(header(&with, "Content-Type"), Some("application/json"));
    assert_eq!(with.body.as_deref(), Some("{}"));
    let without = server(&fake).request(Method::Get, "/Items", None);
    assert!(without.headers.is_empty());
    assert!(without.pinned.is_none() && without.deadline.is_none());
    let carried = Server::<Spoken>::carried(&without, "abc");
    assert_eq!(header(&carried, "X-Token"), Some("token=abc"));
    assert_eq!(server(&fake).endpoint().url("/x"), format!("{BASE}/x"));
}

#[tokio::test]
async fn a_fetch_nothing_answers_is_the_server_unavailable() {
    let fake = Fake::in_turn(vec![Answer::reply(200, "bytes")]);
    let client = server(&fake);
    let request = client.request(Method::Get, "/Items/1/Images/Primary", None);
    assert_eq!(
        client
            .fetch(&request, 64)
            .await
            .ok()
            .map(|fetched| fetched.status),
        Some(200)
    );
    assert!(matches!(
        client.fetch(&request, 64).await,
        Err(Failure::Unavailable { service }) if service == "spoken"
    ));
}

#[tokio::test]
async fn the_administrator_signs_in_once_and_the_session_is_carried_after() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, "[]"),
        Answer::reply(200, "[]"),
    ]);
    let client = server(&fake);
    for _ in 0..2 {
        let answered = client
            .as_admin_naming(Method::Get, |admin| format!("/Users/{admin}/Items"), None)
            .await;
        assert_eq!(answered.ok().map(|response| response.status), Some(200));
    }
    let asked = fake.requests();
    assert_eq!(
        asked
            .iter()
            .map(|request| request.url.clone())
            .collect::<Vec<_>>(),
        [
            format!("{BASE}{SIGN_IN}"),
            format!("{BASE}/Users/admin-1/Items"),
            format!("{BASE}/Users/admin-1/Items"),
        ]
    );
    let signing_in = asked.first();
    assert_eq!(
        signing_in.and_then(|request| header(request, "X-Signing-In")),
        Some(format!("device={ADAPTER_DEVICE}").as_str())
    );
    assert!(signing_in
        .and_then(|request| request.body.as_deref())
        .is_some_and(|body| body.contains(r#""Username":"admin""#)));
    assert!(asked
        .iter()
        .skip(1)
        .all(|request| header(request, "X-Token") == Some("token=token-1")));
}

#[tokio::test]
async fn a_session_the_server_no_longer_takes_is_opened_again_once() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, "[]"),
        Answer::reply(401, ""),
        Answer::reply(200, SIGNED_IN_AGAIN),
        Answer::reply(204, ""),
    ]);
    let client = server(&fake);
    assert!(client.as_admin(Method::Get, "/Items", None).await.is_ok());
    let again = client
        .as_admin(Method::Post, "/Items", Some("{}".to_owned()))
        .await;
    assert_eq!(again.ok().map(|response| response.status), Some(204));
    let last = fake.requests().pop();
    assert_eq!(
        last.as_ref().and_then(|request| header(request, "X-Token")),
        Some("token=token-2")
    );
    assert_eq!(last.and_then(|request| request.body).as_deref(), Some("{}"));
}

/// A server that logs an account's earlier session out when it signs in again from the
/// same device, answering each request only after every other one had a turn.
#[derive(Default)]
struct OneSession(Mutex<usize>);

#[async_trait]
impl Http for OneSession {
    async fn send(&self, request: &Request) -> Result<Response, Unreachable> {
        tokio::task::yield_now().await;
        let mut opened = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let (status, body) = if request.url.ends_with(SIGN_IN) {
            *opened += 1;
            let session = format!(r#"{{"AccessToken":"{opened}","User":{{"Id":"admin-1"}}}}"#);
            (200, session)
        } else if header(request, "X-Token") == Some(format!("token={opened}").as_str()) {
            (200, "[]".to_owned())
        } else {
            (401, String::new())
        };
        Ok(Response {
            status,
            headers: Vec::new(),
            body,
        })
    }
}

#[tokio::test]
async fn two_callers_at_once_share_one_sign_in() {
    let http = Arc::new(OneSession::default());
    let client = Server::<Spoken>::new(Arc::clone(&http) as _, BASE, administrator());
    let (one, other) = tokio::join!(
        client.as_admin(Method::Get, "/Library", None),
        client.as_admin(Method::Get, "/Sessions", None),
    );
    assert_eq!(one.ok().map(|response| response.status), Some(200));
    assert_eq!(other.ok().map(|response| response.status), Some(200));
    assert_eq!(*http.0.lock().unwrap_or_else(PoisonError::into_inner), 1);
}

#[tokio::test]
async fn a_session_refused_straight_after_its_sign_in_is_opened_again_once() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(401, ""),
        Answer::reply(200, SIGNED_IN_AGAIN),
        Answer::reply(200, "[]"),
    ]);
    let answered = server(&fake).as_admin(Method::Get, "/Library", None).await;
    assert_eq!(answered.ok().map(|response| response.status), Some(200));
    assert_eq!(fake.requests().len(), 4);

    let shut = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(401, ""),
        Answer::reply(200, SIGNED_IN_AGAIN),
        Answer::reply(401, ""),
    ]);
    let refused = server(&shut).as_admin(Method::Get, "/Library", None).await;
    assert_eq!(refused.ok().map(|response| response.status), Some(401));
    assert_eq!(shut.requests().len(), 4);
}

#[tokio::test]
async fn a_sign_in_refused_opening_nothing_or_naming_no_account_is_refused() {
    for (answer, said) in [
        (Answer::reply(400, "bad"), "HTTP 400: bad"),
        (
            Answer::reply(200, "not json"),
            "the sign-in was not accepted",
        ),
        (
            Answer::reply(200, r#"{"AccessToken":"","User":{"Id":"admin-1"}}"#),
            "the sign-in opened no session",
        ),
        (
            Answer::reply(200, r#"{"AccessToken":"t","User":{"Id":"guest"}}"#),
            "the sign-in named no account Spoken could hold",
        ),
    ] {
        let fake = Fake::in_turn(vec![answer]);
        let refused = server(&fake).as_admin(Method::Get, "/Items", None).await;
        assert!(
            matches!(&refused, Err(Failure::Refused { detail, .. }) if detail.contains(said)),
            "{refused:?}"
        );
    }
    let unauthorised = Fake::in_turn(vec![Answer::reply(401, "")]);
    assert!(matches!(
        server(&unauthorised)
            .as_admin(Method::Get, "/Items", None)
            .await,
        Err(Failure::Unauthorised { .. })
    ));
}

#[tokio::test]
async fn with_no_credential_held_nothing_is_asked() {
    let fake = Fake::silent();
    let client = Server::<Spoken>::new(Arc::clone(&fake) as _, BASE, Arc::new(Nothing));
    let refused = client.as_admin(Method::Get, "/Items", None).await;
    assert!(
        matches!(&refused, Err(Failure::Refused { detail, .. })
            if detail == "this adapter holds no credential for Spoken: nothing written"),
        "{refused:?}"
    );
    assert!(fake.requests().is_empty());
}

#[test]
fn what_the_server_could_not_hold_or_does_not_offer_is_named_in_its_words() {
    let fake = Fake::silent();
    assert!(matches!(
        server(&fake).misshapen("an item"),
        Failure::Refused { detail, .. } if detail == "that is not an item Spoken could hold"
    ));
    assert!(matches!(
        Server::<Spoken>::unsupported("never"),
        Failure::Unsupported { service, detail } if service == "spoken" && detail == "never"
    ));
}

#[derive(serde::Deserialize)]
struct Dated {
    #[serde(default, deserialize_with = "moment")]
    at: Option<lemonfiber_ports::Instant>,
}

#[test]
fn a_moment_is_read_where_it_names_an_instant_after_the_server_s_never() {
    let read = |json: &str| {
        serde_json::from_str::<Dated>(json)
            .ok()
            .and_then(|dated| dated.at)
            .map(lemonfiber_ports::Instant::seconds)
    };
    assert_eq!(
        read(r#"{"at":"1970-01-02T00:00:00.0000000Z"}"#),
        Some(86_400)
    );
    assert_eq!(read(r#"{"at":"0001-01-01T00:00:00.0000000Z"}"#), None);
    assert_eq!(read(r#"{"at":"soon"}"#), None);
    assert_eq!(read(r#"{"at":null}"#), None);
    assert!(serde_json::from_str::<Dated>(r#"{"at":1}"#).is_err());
}

#[test]
fn each_kind_is_filed_under_its_item_type() {
    assert_eq!(item_type(Kind::Tv), "Series");
    assert_eq!(item_type(Kind::Movies), "Movie");
}
