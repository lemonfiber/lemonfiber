//! No name leaves this machine, by any road, whatever an alert or a service says.

use std::collections::BTreeSet;
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{backend, machine, owe, NOW};
use crate::alert::Moment;
use crate::model::{BackendKind, ChosenBy};
use crate::notify::backends::{Backend, Held, Kept};
use crate::notify::events::{told, Event, Happened};
use crate::notify::sending::{send, Message};
use crate::ports::http::Request;
use crate::test_support::every_alert::{kinds, named, naming, NAMES};

/// Each kind of back-end a message is sent to.
const ROADS: [BackendKind; 4] = [
    BackendKind::Ntfy,
    BackendKind::Gotify,
    BackendKind::Webhook,
    BackendKind::Apprise,
];

/// One back-end of each kind, told nothing yet.
fn every_road() -> Kept {
    Kept {
        backends: ROADS
            .into_iter()
            .map(|kind| Backend {
                kind,
                ..backend("home", ChosenBy::Operator)
            })
            .collect(),
        told: Some(Vec::new()),
    }
}

/// Everything a request carries, as one text.
fn carried(request: &Request) -> String {
    let headers = request
        .headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}"));
    std::iter::once(request.url.clone())
        .chain(headers)
        .chain(request.body.clone())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether `text` holds a name, which one, as it is or as JSON writes it.
fn leaked(text: &str) -> Option<&'static str> {
    NAMES.into_iter().find(|name| text.contains(name))
}

#[tokio::test]
async fn no_alert_of_any_kind_sends_a_name_to_any_back_end() {
    let http = Fake::always(Answer::reply(200, "{\"id\":\"a\"}"));
    let ctx = machine("notify-no-name", Arc::clone(&http));
    let held = Held {
        token: Some("a-token".to_owned()),
        reader: None,
    };
    let mut sent = 0;
    for kind in kinds().into_iter().chain(["brand.new".to_owned()]) {
        for moment in [Moment::Onset, Moment::Resolved] {
            let mut kept = every_road();
            owe(&mut kept, &[naming(&kind, moment)], &BTreeSet::new(), NOW);
            for one in &kept.backends {
                assert_eq!(one.owed.len(), 1, "{kind} is owed to {:?}", one.kind);
                for owed in &one.owed {
                    let message = Message {
                        kind: owed.kind,
                        summary: owed.summary.clone(),
                        urgent: owed.urgent,
                        at: owed.at,
                    };
                    let _ = send(&ctx, one, &held, &message).await;
                    sent += 1;
                }
            }
        }
    }
    let requests = http.requests();
    assert_eq!(requests.len(), sent, "every message went out");
    for request in &requests {
        let text = carried(request);
        assert_eq!(leaked(&text), None, "{text}");
    }
}

#[test]
fn nothing_a_service_tells_the_core_is_told_on_with_a_name() {
    for happened in [
        Happened::Imported,
        Happened::Added,
        Happened::Failed,
        Happened::Health,
    ] {
        for cleared in [false, true] {
            let event = Event {
                event: happened,
                reference: Some(named()),
                name: named(),
                reason: Some(named()),
                cleared,
            };
            let (_, _, said) = told("reader", &event);
            assert_eq!(leaked(said.as_str()), None, "{}", said.as_str());
        }
    }
}
