use std::sync::{Arc, Mutex};

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{ActedOn, Applied, Claimed, Declining as _, Failure, Invitations};
use serde_json::Value;

use crate::capabilities::invite::decline;

use super::{Bounds, Contracted, Witness, DEADLINE, LARGEST};

/// Records what it was told.
#[derive(Default)]
struct Told(Mutex<Vec<String>>);

impl Witness for Told {
    fn nonconforming(&self, operation: &str, why: &str) {
        if let Ok(mut told) = self.0.lock() {
            told.push(format!("{operation}: {why}"));
        }
    }
}

impl Told {
    fn count(&self) -> usize {
        self.0.lock().map(|told| told.len()).unwrap_or_default()
    }
}

/// An adapter answering `answer`, and what it was told about answers outside the contract.
fn adapter(answer: Answer) -> (Arc<Fake>, Contracted, Arc<Told>) {
    let fake = Fake::always(answer);
    let told = Arc::new(Told::default());
    let client = Contracted::new(fake.clone(), "http://adapter:8080/", "plex-adapter", "k3y")
        .witnessed_by(told.clone());
    (fake, client, told)
}

async fn asked<R: serde::de::DeserializeOwned>(client: &Contracted) -> Result<R, Failure> {
    client
        .call(
            "download.torrent",
            1,
            "moved",
            Bounds::STANDARD,
            &Value::Null,
            &"2026-10",
        )
        .await
}

#[tokio::test]
async fn a_call_is_a_keyed_post_to_its_path_and_its_answer_is_read() {
    let (fake, client, told) = adapter(Answer::reply(200, "7"));
    assert_eq!(asked::<u32>(&client).await.ok(), Some(7));
    let request = fake.request();
    assert_eq!(
        request.as_ref().map(|request| request.method),
        Some(Method::Post)
    );
    assert_eq!(
        request.as_ref().map(|request| request.url.as_str()),
        Some("http://adapter:8080/lemonfiber/download.torrent/v1/moved")
    );
    assert!(request.as_ref().is_some_and(|request| request
        .headers
        .contains(&("Authorization".to_owned(), "Bearer k3y".to_owned()))));
    assert_eq!(
        request.and_then(|request| request.body).as_deref(),
        Some("\"2026-10\"")
    );
    assert_eq!(told.count(), 0);
}

#[tokio::test]
async fn only_an_answer_with_nothing_to_say_may_be_empty() {
    let (_, client, told) = adapter(Answer::reply(204, ""));
    assert!(asked::<()>(&client).await.is_ok());
    let (_, client, told_empty) = adapter(Answer::reply(200, ""));
    assert!(matches!(
        asked::<Option<u32>>(&client).await,
        Err(Failure::Refused { .. })
    ));
    assert_eq!((told.count(), told_empty.count()), (0, 1));
}

#[tokio::test]
async fn a_reset_reads_as_applied_once_the_upstream_restarts_and_only_so() {
    let (_, client, told) = adapter(Answer::reply(205, ""));
    assert_eq!(
        asked::<Applied>(&client).await.ok(),
        Some(Applied::OnRestart)
    );
    let (_, client, told_now) = adapter(Answer::reply(204, ""));
    assert_eq!(asked::<Applied>(&client).await.ok(), Some(Applied::Now));
    let (_, client, told_unit) = adapter(Answer::reply(205, ""));
    assert!(matches!(
        asked::<()>(&client).await,
        Err(Failure::Refused { .. })
    ));
    let (_, client, told_said) = adapter(Answer::reply(205, "null"));
    assert!(matches!(
        asked::<Applied>(&client).await,
        Err(Failure::Refused { .. })
    ));
    assert_eq!(
        (
            told.count(),
            told_now.count(),
            told_unit.count(),
            told_said.count()
        ),
        (0, 0, 1, 1)
    );
}

#[tokio::test]
async fn an_answer_outside_the_contract_is_refused_and_witnessed() {
    let outside = [
        Answer::reply(200, "\"seven\""),
        Answer::reply(418, "7"),
        Answer::reply(200, " ".repeat(LARGEST + 1)),
        Answer::served(
            503,
            "application/problem+json",
            r#"{"type":"refused","detail":"x"}"#,
        ),
        Answer::served(500, "application/problem+json", r#"{"nonsense":true}"#),
    ];
    for answer in outside {
        let (_, client, told) = adapter(answer);
        assert!(matches!(
            asked::<u32>(&client).await,
            Err(Failure::Refused { .. })
        ));
        assert_eq!(told.count(), 1);
    }
}

#[tokio::test]
async fn a_declared_refusal_is_read_as_the_failure_it_names() {
    let (_, client, told) = adapter(Answer::served(
        503,
        "application/problem+json; charset=utf-8",
        r#"{"type":"unavailable","detail":"plex is down"}"#,
    ));
    assert!(matches!(
        asked::<u32>(&client).await,
        Err(Failure::Unavailable { service }) if service == "plex-adapter"
    ));
    assert_eq!(told.count(), 0);
}

#[tokio::test]
async fn a_refused_key_and_an_absent_adapter_are_told_apart() {
    let (_, client, _) = adapter(Answer::reply(401, ""));
    assert!(matches!(
        asked::<u32>(&client).await,
        Err(Failure::Unauthorised { .. })
    ));
    let client = Contracted::new(Fake::silent(), "http://adapter:8080", "plex-adapter", "k3y");
    assert!(matches!(
        asked::<u32>(&client).await,
        Err(Failure::Unavailable { .. })
    ));
}

#[test]
fn the_key_is_never_in_what_is_debugged() {
    let client = Contracted::new(Fake::silent(), "http://adapter:8080", "plex-adapter", "k3y");
    let debugged = format!("{client:?}");
    assert!(!debugged.contains("k3y"));
    assert_eq!(client.service(), "plex-adapter");
}

/// A client nobody keeps standing for still refuses what is outside the contract.
#[tokio::test]
async fn an_unwitnessed_client_still_refuses_an_answer_outside_the_contract() {
    let client = Contracted::new(
        Fake::always(Answer::reply(204, "7")),
        "http://adapter:8080",
        "plex-adapter",
        "k3y",
    );
    assert!(matches!(
        asked::<()>(&client).await,
        Err(Failure::Refused { .. })
    ));
}

#[tokio::test]
async fn a_request_that_cannot_be_written_is_refused_and_never_sent() {
    let (fake, client, _) = adapter(Answer::reply(200, "7"));
    // JSON keys are strings, so a map keyed by pairs has no JSON to be written as.
    let unwritable = std::collections::BTreeMap::from([((1_u8, 2_u8), 3_u8)]);
    assert!(matches!(
        client
            .call::<_, u32>(
                "download.torrent",
                1,
                "moved",
                Bounds::STANDARD,
                &Value::Null,
                &unwritable
            )
            .await,
        Err(Failure::Refused { .. })
    ));
    assert!(fake.request().is_none());
}

#[tokio::test]
async fn an_answer_that_is_not_text_is_refused_and_witnessed() {
    let told = Arc::new(Told::default());
    let client = Contracted::new(
        Fake::always(Answer::Octets {
            status: 200,
            bytes: vec![0xff, 0xfe],
        }),
        "http://adapter:8080",
        "plex-adapter",
        "k3y",
    )
    .witnessed_by(told.clone());
    assert!(matches!(
        asked::<u32>(&client).await,
        Err(Failure::Refused { .. })
    ));
    assert_eq!(told.count(), 1);
}

#[tokio::test]
async fn an_answer_is_read_up_to_the_bound_its_operation_declares() {
    let (_, client, told) = adapter(Answer::reply(200, format!("\"{}\"", "a".repeat(LARGEST))));
    let read: Result<String, Failure> = client
        .call(
            "media.serve",
            1,
            "picture",
            Bounds {
                largest: LARGEST * 2,
                deadline: DEADLINE,
            },
            &Value::Null,
            &(),
        )
        .await;
    assert_eq!(read.ok().map(|answer| answer.len()), Some(LARGEST));
    assert_eq!(told.count(), 0);
}

#[tokio::test]
async fn an_adapter_is_asked_what_it_is_by_a_keyed_get() {
    let about = r#"{"speaks":["media.serve@1"],"upstream":"a media server","releases":[]}"#;
    let (fake, client, told) = adapter(Answer::reply(200, about));
    let said = client.about().await;
    assert_eq!(
        said.ok().map(|about| about.speaks),
        Some(vec!["media.serve@1".to_owned()])
    );
    let request = fake.request();
    assert_eq!(
        request
            .as_ref()
            .map(|request| (request.method, request.url.as_str())),
        Some((
            Method::Get,
            "http://adapter:8080/lemonfiber/adapter/v1/about"
        ))
    );
    assert_eq!(request.and_then(|request| request.body), None);
    assert_eq!(told.count(), 0);

    let (_, client, told) = adapter(Answer::reply(200, r#"{"speaks":[]}"#));
    assert!(matches!(client.about().await, Err(Failure::Refused { .. })));
    assert_eq!(told.count(), 1);
}

#[tokio::test]
async fn an_adapter_is_asked_whether_its_upstream_answers_by_a_keyed_get() {
    let (fake, client, told) = adapter(Answer::reply(200, "false"));
    assert_eq!(client.ready().await.ok(), Some(false));
    let request = fake.request();
    assert_eq!(
        request
            .as_ref()
            .map(|request| (request.method, request.url.as_str())),
        Some((
            Method::Get,
            "http://adapter:8080/lemonfiber/adapter/v1/ready"
        ))
    );
    assert!(request.is_some_and(|request| request
        .headers
        .contains(&("Authorization".to_owned(), "Bearer k3y".to_owned()))));
    assert_eq!(told.count(), 0);

    let (_, client, _) = adapter(Answer::reply(200, "true"));
    assert_eq!(client.ready().await.ok(), Some(true));

    let (_, client, told) = adapter(Answer::reply(200, "{}"));
    assert!(matches!(client.ready().await, Err(Failure::Refused { .. })));
    assert_eq!(told.count(), 1);

    let (_, client, _) = adapter(Answer::reply(401, ""));
    assert!(matches!(
        client.ready().await,
        Err(Failure::Unauthorised { .. })
    ));
}

#[tokio::test]
async fn a_call_without_the_key_carries_none_and_answers_its_status() {
    let (fake, client, told) = adapter(Answer::reply(401, ""));
    let serve = crate::capabilities::media::serve::capability();
    let first = serve.operations.first();
    let status = match first {
        Some(operation) => client.unkeyed(operation).await.ok(),
        None => None,
    };
    assert_eq!(status, Some(401));
    let request = fake.request();
    assert!(request.as_ref().is_some_and(|request| !request
        .headers
        .iter()
        .any(|(name, _)| name == "Authorization")));
    assert_eq!(
        request.and_then(|request| request.body).as_deref(),
        Some("{}")
    );
    assert_eq!(told.count(), 0);

    let silent = Contracted::new(Fake::silent(), "http://adapter:8080", "plex-adapter", "k3y");
    match first {
        Some(operation) => assert!(matches!(
            silent.unkeyed(operation).await,
            Err(Failure::Unavailable { .. })
        )),
        None => unreachable!("media.serve carries operations"),
    }
}

#[tokio::test(start_paused = true)]
async fn an_answer_past_the_deadline_from_an_adapter_that_took_the_call_is_refused_and_witnessed() {
    let told = Arc::new(Told::default());
    let client = Contracted::new(Fake::late(), "http://adapter:8080/", "plex-adapter", "k3y")
        .witnessed_by(told.clone());
    let started = tokio::time::Instant::now();

    let answered: Result<serde_json::Value, Failure> = asked(&client).await;

    assert!(
        matches!(answered, Err(Failure::Refused { .. })),
        "{answered:?}"
    );
    assert_eq!(started.elapsed(), DEADLINE);
    assert_eq!(told.count(), 1);
}

#[tokio::test]
async fn an_adapter_that_refused_the_connection_is_absent_and_not_witnessed() {
    let (_, client, told) = adapter(Answer::Silent);
    let answered: Result<serde_json::Value, Failure> = asked(&client).await;
    assert!(
        matches!(answered, Err(Failure::Unavailable { .. })),
        "{answered:?}"
    );
    assert!(matches!(
        client.about().await,
        Err(Failure::Unavailable { .. })
    ));
    assert_eq!(told.count(), 0);
}

#[tokio::test]
async fn a_call_carries_its_operations_deadline_to_the_transport() {
    let (fake, client, _) = adapter(Answer::reply(200, "7"));
    let _: Result<u32, Failure> = asked(&client).await;
    assert_eq!(
        fake.request().and_then(|request| request.deadline),
        Some(DEADLINE)
    );
}

#[tokio::test(start_paused = true)]
async fn an_operation_declaring_a_longer_deadline_is_awaited_that_long() {
    let told = Arc::new(Told::default());
    let client = Contracted::new(
        Fake::late(),
        "http://adapter:8080/",
        "solver-adapter",
        "k3y",
    )
    .witnessed_by(told.clone());
    let solve = crate::capabilities::indexer::proxy::capability();
    let declared = solve
        .operations
        .iter()
        .find(|operation| operation.name == "solve")
        .map(|operation| operation.bounds);
    let started = tokio::time::Instant::now();

    let answered: Result<serde_json::Value, Failure> = client
        .call(
            "indexer.proxy",
            1,
            "solve",
            declared.unwrap_or(Bounds::STANDARD),
            &Value::Null,
            &(),
        )
        .await;

    assert!(matches!(answered, Err(Failure::Refused { .. })));
    assert!(declared.is_some_and(|bounds| bounds.deadline > DEADLINE));
    assert_eq!(
        Some(started.elapsed()),
        declared.map(|bounds| bounds.deadline)
    );
    assert_eq!(told.count(), 1);
}

#[tokio::test]
async fn a_refusal_of_what_was_asked_is_read_only_at_its_own_status() {
    let refusal = r#"{"type":"disallowed","detail":"a page inside the household"}"#;
    let (_, client, told) = adapter(Answer::served(400, "application/problem+json", refusal));
    assert!(matches!(
        asked::<u32>(&client).await,
        Err(Failure::Disallowed { service, detail })
            if service == "plex-adapter" && detail == "a page inside the household"
    ));
    assert_eq!(told.count(), 0);
    let (_, client, told) = adapter(Answer::served(500, "application/problem+json", refusal));
    assert!(matches!(
        asked::<u32>(&client).await,
        Err(Failure::Refused { .. })
    ));
    assert_eq!(told.count(), 1);
}

/// What a decline service declaring `speaks` came to when it was handed a key and the server
/// it acts on, with whether it was sent anything and how often it was called nonconforming.
async fn handed(speaks: &[&str]) -> (Result<(), Failure>, bool, usize) {
    let (fake, client, told) = adapter(Answer::reply(200, "null"));
    let speaks: Vec<String> = speaks.iter().map(|spoken| (*spoken).to_owned()).collect();
    let server = ActedOn {
        native: "native".to_owned(),
        address: "https://media:8920".to_owned(),
    };
    let answered = decline::Adapter(client.declaring(&speaks))
        .hold("k", &[], Some(server))
        .await;
    (answered, fake.request().is_some(), told.count())
}

#[tokio::test]
async fn a_field_added_after_the_declared_minor_is_never_sent_and_is_not_the_adapters_fault() {
    for speaks in [&["invite.decline@1"][..], &["media.serve@1.9"], &[]] {
        let (answered, sent, told) = handed(speaks).await;
        assert!(
            matches!(
                &answered,
                Err(Failure::Refused { service, detail })
                    if service == "plex-adapter"
                        && detail.contains("invite.decline@1 at minor 0")
                        && detail.contains("server came at minor 1")
            ),
            "{speaks:?}: {answered:?}"
        );
        assert!(!sent, "{speaks:?}");
        assert_eq!(told, 0, "{speaks:?}");
    }
}

#[tokio::test]
async fn a_field_is_sent_to_an_adapter_declaring_the_minor_it_was_added_at() {
    let (answered, sent, told) = handed(&["invite.decline@1.1"]).await;
    assert!(answered.is_ok(), "{answered:?}");
    assert!(sent);
    assert_eq!(told, 0);
}

/// What a decline service declaring `spoken` was sent of the invitations handed to it, how a
/// claimed account is told among them where `told`, or why it was sent nothing.
async fn invitations_sent(spoken: &str, told: bool) -> Result<String, Failure> {
    let (fake, client, _) = adapter(Answer::reply(200, "null"));
    let invitations = Invitations {
        claimed: told.then_some(Claimed::OwnWrites),
        invitations: Vec::new(),
        least: None,
    };
    decline::Adapter(client.declaring(&[spoken.to_owned()]))
        .apply_invitations(&invitations)
        .await?;
    let sent = fake.request().and_then(|request| request.body);
    Ok(sent.unwrap_or_default())
}

#[tokio::test]
async fn a_field_that_may_be_left_out_from_a_minor_is_sent_below_it_and_not_missed_from_it() {
    for spoken in [
        "invite.decline@1",
        "invite.decline@1.1",
        "invite.decline@1.2",
    ] {
        let sent = invitations_sent(spoken, true).await.unwrap_or_default();
        assert!(sent.contains("claimed"), "{spoken}: {sent}");
    }
    let sent = invitations_sent("invite.decline@1.2", false).await;
    assert!(sent.is_ok_and(|sent| !sent.contains("claimed") && !sent.is_empty()));
}

#[tokio::test]
async fn a_field_an_adapter_has_to_be_told_is_never_left_out() {
    let refused = invitations_sent("invite.decline@1.1", false).await;
    assert!(
        matches!(
            &refused,
            Err(Failure::Refused { detail, .. })
                if detail.contains("invitations.claimed may be left out only from minor 2")
        ),
        "{refused:?}"
    );
}
