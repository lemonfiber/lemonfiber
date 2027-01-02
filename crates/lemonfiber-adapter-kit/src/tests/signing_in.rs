//! An adapter whose upstream refuses the account it signs in with, asked through the kit.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use lemonfiber_contract::capabilities::subtitles::fetch;
use lemonfiber_contract::wire::{ACT, OPERATORS};
use lemonfiber_contract::{Refusal, Served};
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::passwords::a_password;
use tower::ServiceExt as _;

use super::{KEY, statement};
use crate::Kit;
use crate::endpoint::Endpoint;
use crate::signing::{CountedBy, Judged, Limits, Signing};

const ANSWERS_AFTER: Duration = Duration::from_millis(50);

/// The adapter, and how many sign-ins its upstream was sent.
fn adapter() -> (Kit, Arc<AtomicU32>) {
    let sent = Arc::new(AtomicU32::new(0));
    let signing = Arc::new(Signing::new(Limits {
        shuts_out_at: 5,
        counted_by: CountedBy::Account,
        counts_for: None,
        forgets_once_taken: false,
        at_once: 1,
        shut_for: Duration::ZERO,
        rates: &[],
    }));
    let endpoint = Arc::new(Endpoint::new(Fake::silent(), "http://upstream", "upstream"));
    let (word, counted) = (a_password(), Arc::clone(&sent));
    let served = Served::new(fetch::CAPABILITY, fetch::MAJOR, move |_, _| {
        let (signing, endpoint) = (Arc::clone(&signing), Arc::clone(&endpoint));
        let (word, counted) = (word.clone(), Arc::clone(&counted));
        Box::pin(async move {
            let sending = async {
                counted.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(ANSWERS_AFTER).await;
            };
            let account = ["lemonfiber", word.as_str()];
            let came_to = signing
                .presenting(&account, sending, |()| Judged::Refused)
                .await;
            let failure =
                came_to.map_or_else(|held| endpoint.held(held), |()| endpoint.unauthorised());
            Err(Refusal::from(&failure))
        })
    });
    (Kit::new(KEY, statement()).serving(served), sent)
}

fn asking(act: Option<&str>) -> Request<Body> {
    let asking = Request::builder()
        .method("POST")
        .uri("/lemonfiber/subtitles.fetch/v1/watching")
        .header("authorization", format!("Bearer {KEY}"));
    let asking = match act {
        Some(act) => asking.header(ACT, act),
        None => asking,
    };
    asking.body(Body::from("{}")).unwrap_or_default()
}

/// The refusal `kit` answers, asked with `act` in the header of an act.
async fn refusal(kit: &Kit, act: Option<&str>) -> Option<Refusal> {
    let Ok(response) = kit.clone().router().oneshot(asking(act)).await;
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    let body = to_bytes(response.into_body(), usize::MAX).await.ok()?;
    serde_json::from_slice(&body).ok()
}

#[tokio::test(start_paused = true)]
async fn a_refusal_from_memory_says_it_is_one_and_an_act_of_the_operators_asks_once_more() {
    let (kit, sent) = adapter();
    let mut answered = Vec::new();

    for act in [None, None, Some("somebody"), Some(OPERATORS), None] {
        let said = refusal(&kit, act).await;
        answered.push(said.map(|refusal| refusal.remembered));
    }

    let remembered = [false, true, true, false, true].map(Some);
    assert_eq!(answered, remembered);
    assert_eq!(sent.load(Ordering::SeqCst), 2);
}

/// Whoever asked went away before the upstream answered: the refusal counts all the same.
#[tokio::test(start_paused = true)]
async fn a_refusal_nobody_waited_for_is_remembered() {
    let (kit, sent) = adapter();
    let gone = tokio::time::timeout(ANSWERS_AFTER / 2, refusal(&kit, None)).await;
    assert!(gone.is_err());
    tokio::time::sleep(ANSWERS_AFTER).await;

    let next = refusal(&kit, None).await;

    assert_eq!(next.map(|refusal| refusal.remembered), Some(true));
    assert_eq!(sent.load(Ordering::SeqCst), 1);
}
