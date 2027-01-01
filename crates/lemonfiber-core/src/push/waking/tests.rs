//! A wake that cannot be drawn, sealed or carried is a failure, never a message sent.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::phones::{a_phone_key, a_phone_secret};
use lemonfiber_fixtures::ports::Chance;

use super::{delivered, saying, woke};
use crate::alert::{Moment, Outside};
use crate::app::Ctx;
use crate::config::Settings;
use crate::instant::Instant;
use crate::model::DeliveryOutcome;
use crate::ports::http::Http;
use crate::push::request::carried;
use crate::push::{Kept, Record, Saying};

fn record(auth: &str) -> Record {
    Record {
        name: "pixel".to_owned(),
        endpoint: "https://push.example/a".to_owned(),
        p256dh: a_phone_key(),
        auth: auth.to_owned(),
        registered: Instant::EPOCH,
        owing: vec![Saying {
            title: "lemonfiber".to_owned(),
            says: Outside::written("Something stopped"),
        }],
        owner: None,
        wakes: Vec::new(),
        last: None,
        failures: Vec::new(),
        proven: None,
        said: Vec::new(),
    }
}

fn readable() -> Record {
    record(&a_phone_secret())
}

fn reaching(http: &Arc<Fake>, name: &str) -> Ctx {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named(name);
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(dir.join("config"));
    crate::test_support::a_context()
        .holding(dir_scratch)
        .settings(Settings {
            env_file: Some(dir.join("config").join(".env")),
            ..Settings::default()
        })
        .build()
        .with_http(Arc::clone(http) as Arc<dyn Http>)
}

fn failed(outcome: &(DeliveryOutcome, bool)) -> bool {
    matches!(outcome, (DeliveryOutcome::Failed(_), false))
}

#[tokio::test]
async fn a_phone_whose_secret_cannot_be_read_is_sent_nothing() {
    let http = Fake::always(Answer::reply(201, ""));

    let outcome = woke(
        &reaching(&http, "push-unsealed"),
        &record("not base64url!"),
        "w1",
    )
    .await;

    assert!(failed(&outcome), "{outcome:?}");
    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn a_stack_with_nowhere_to_keep_its_waking_key_sends_nothing_unsigned() {
    let http = Fake::always(Answer::reply(201, ""));
    let nowhere = crate::test_support::a_context()
        .build()
        .with_http(Arc::clone(&http) as Arc<dyn Http>);

    let outcome = woke(&nowhere, &readable(), "w1").await;

    assert!(failed(&outcome), "{outcome:?}");
    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn a_distributor_that_cannot_be_reached_is_a_failure_and_not_gone() {
    let http = Fake::silent();

    let outcome = woke(&reaching(&http, "push-unreached"), &readable(), "w1").await;

    assert!(failed(&outcome), "{outcome:?}");
    assert_eq!(http.requests().len(), 1);
}

#[tokio::test]
async fn a_distributor_that_cannot_be_reached_is_named_by_its_host_and_fingerprint() {
    let http = Fake::silent();

    let outcome = woke(&reaching(&http, "push-unreached-named"), &readable(), "w1").await;

    let DeliveryOutcome::Failed(said) = outcome.0 else {
        unreachable!("an unreachable distributor is a failure: {outcome:?}");
    };
    let fingerprint = crate::push::fingerprint_of("https://push.example/a");
    assert!(
        said.starts_with(&format!(
            "push.example ({fingerprint}) could not be reached"
        )),
        "{said}"
    );
    assert!(!said.contains("push.example/a"), "{said}");
}

/// What is asked of the service that carries a wake: to hold it for a day, to hand it over on
/// a low battery, and nothing else that it could tell one wake from another by.
#[tokio::test]
async fn a_wake_is_held_for_a_day_and_is_urgent() {
    let http = Fake::distributing(vec![("", Answer::reply(201, ""))]);

    let outcome = woke(&reaching(&http, "push-headed"), &readable(), "w1").await;

    assert_eq!(outcome, (DeliveryOutcome::Sent, false));
    let sent = http.octets();
    let [(request, sealed)] = sent.as_slice() else {
        unreachable!("one message is sent: {sent:?}");
    };
    assert_eq!(request.url, "https://push.example/a");
    let mut headers: Vec<_> = request
        .headers
        .iter()
        .filter(|(name, _)| name != "Authorization")
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    headers.sort_unstable();
    assert_eq!(
        headers,
        [
            ("Content-Encoding", "aes128gcm"),
            ("Content-Type", "application/octet-stream"),
            ("TTL", "86400"),
            ("Urgency", "high"),
        ]
    );
    let (header, delimiter, tag) = (86, 1, 16);
    assert_eq!(
        sealed.len(),
        header + carried(&readable(), "w1").len() + delimiter + tag
    );
}

#[tokio::test]
async fn only_an_endpoint_answered_as_gone_is_gone_and_any_other_refusal_is_its_status() {
    for (status, sent, gone) in [
        (200, true, false),
        (201, true, false),
        (204, true, false),
        (400, false, false),
        (403, false, false),
        (404, false, true),
        (410, false, true),
        (413, false, false),
        (429, false, false),
        (503, false, false),
    ] {
        let http = Fake::distributing(vec![("", Answer::reply(status, ""))]);

        let (outcome, over) = woke(&reaching(&http, "push-answered"), &readable(), "w1").await;

        assert_eq!(over, gone, "{status}");
        match outcome {
            DeliveryOutcome::Failed(said) => {
                assert!(!sent && said.starts_with(&status.to_string()), "{said}");
                assert_eq!(said == status.to_string(), !gone, "{said}");
            }
            other => assert!(
                sent && other == DeliveryOutcome::Sent,
                "{status}: {other:?}"
            ),
        }
    }
}

/// An address kept before with a login in it is sent nothing, and its failure says why.
#[tokio::test]
async fn an_address_kept_with_a_login_is_sent_nothing_and_says_so() {
    let http = Fake::always(Answer::reply(201, ""));
    let kept = Record {
        endpoint: "https://ada:pw@push.example/a".to_owned(),
        ..readable()
    };

    let outcome = woke(&reaching(&http, "push-login"), &kept, "w1").await;

    assert!(
        matches!(&outcome, (DeliveryOutcome::Failed(said), false) if said.contains("login") && !said.contains("ada")),
        "{outcome:?}"
    );
    assert!(http.requests().is_empty());
}

/// A registration kept before that names no address, and one whose key is no point on the
/// curve, are sent nothing, and each failure says which it is.
#[tokio::test]
async fn a_registration_kept_that_nothing_can_be_sent_to_says_what_is_wrong() {
    let off_the_curve = [&[4_u8][..], &[1; 64]].concat();
    for (kept, why) in [
        (
            Record {
                endpoint: "no address".to_owned(),
                ..readable()
            },
            "the phone registers again",
        ),
        (
            Record {
                p256dh: lunarlight_crypto::encode_base64url(&off_the_curve),
                ..readable()
            },
            "could not be encrypted",
        ),
    ] {
        let http = Fake::always(Answer::reply(201, ""));

        let outcome = woke(&reaching(&http, "push-unwritten"), &kept, "w1").await;

        assert!(
            matches!(&outcome, (DeliveryOutcome::Failed(said), false) if said.contains(why)),
            "{outcome:?}"
        );
        assert!(http.requests().is_empty());
    }
}

#[tokio::test]
async fn nothing_is_sent_where_no_id_can_be_drawn_for_a_wake() {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named("push-undrawn");
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(dir.join("config"));
    let http = Fake::always(Answer::reply(201, ""));
    let ctx = crate::test_support::a_context()
        .holding(dir_scratch)
        .settings(Settings {
            env_file: Some(dir.join("config").join(".env")),
            ..Settings::default()
        })
        .build()
        .with_http(Arc::clone(&http) as Arc<dyn Http>)
        .with_random(Arc::new(Chance::exactly(None)));
    let path: PathBuf = crate::push::run::kept_at(&ctx).unwrap_or_default();
    let kept = crate::settings::kept::changed(&path, &mut |kept: &mut Kept| {
        kept.endpoints = vec![readable()];
        Ok(())
    });
    assert!(kept.is_ok());

    delivered(&ctx, &path, "pixel").await;

    assert!(http.requests().is_empty());
    let wakes = crate::push::run::read_kept(&path)
        .ok()
        .and_then(|kept| kept.endpoints.into_iter().next())
        .map(|one| one.wakes);
    assert_eq!(wakes, Some(Vec::new()));
}

/// The message a push service carries holds the wake's id and the endpoint's own name, and
/// the words a phone then reads from the stack are those every other delivery carries.
#[test]
fn a_wake_carries_no_name_and_is_read_in_words_that_hold_none() {
    use crate::test_support::every_alert::{NAMES, kinds, naming};

    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&carried(&readable(), "w1")).ok(),
        Some(serde_json::json!({ "wake": true, "id": "w1", "name": "pixel" }))
    );
    for kind in kinds() {
        for moment in [Moment::Onset, Moment::Resolved] {
            let read = saying(&naming(&kind, moment), &BTreeSet::new());
            for name in NAMES {
                assert!(!read.says.as_str().contains(name), "{kind} tells {name}");
                assert!(!read.title.contains(name), "{kind} is titled {name}");
            }
        }
    }
}
