//! Each new alert owed to every back-end that receives the stack's, delivered, tried again
//! on its schedule, and held where its secret is refused.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{any_configured, is_due, owe, settled, worded, Fanning, LATE};
use crate::alert::{Alert, Moment, Named, Notification, Outside};
use crate::app::Ctx;
use crate::config::Settings;
use crate::error::Severity;
use crate::model::{BackendKind, BackendProof, ChosenBy, DeliveryOutcome};
use crate::notify::backends::{self, Backend, Kept, Owed};
use crate::notify::configuring::{asked, Adding, Asked};
use crate::ports::http::{Http, Method};

mod household;
mod leaving;

const NOW: u64 = 1_793_000_000;

fn alert(check: &str, severity: Severity) -> Alert {
    Alert {
        id: Some(Alert::named(check, 1)),
        check: format!("service.{check}"),
        kind: "service.stopped".to_owned(),
        notification: Notification::Problem,
        moment: Moment::Onset,
        severity,
        summary: format!("{check} stopped"),
        meaning: "nothing works".to_owned(),
        remedies: Vec::new(),
        affected: vec![check.to_owned()],
        exit: None,
    }
}

fn backend(id: &str, chosen_by: ChosenBy) -> Backend {
    Backend {
        id: id.to_owned(),
        kind: BackendKind::Ntfy,
        url: "http://ntfy.home".to_owned(),
        topic: Some("stack".to_owned()),
        chosen_by,
        hosted: false,
        members: None,
        receivers: Vec::new(),
        attempts: 3,
        delays: vec![1, 5],
        proof: BackendProof::Unproven,
        testing: None,
        last: None,
        failures: Vec::new(),
        retry: None,
        owed: Vec::new(),
        added: NOW,
    }
}

fn owed(summary: &'static str) -> Owed {
    Owed {
        kind: Notification::Problem,
        summary: Outside::written(summary),
        urgent: false,
        at: NOW,
        attempts: 0,
        to: None,
        next: None,
    }
}

fn first(backend: &Backend) -> Owed {
    backend
        .owed
        .first()
        .cloned()
        .unwrap_or_else(|| owed("nothing owed"))
}

#[test]
fn nothing_is_owed_at_the_first_reading_and_each_new_alert_after_to_the_operators_alone() {
    let mut kept = Kept {
        backends: vec![
            backend("home", ChosenBy::Operator),
            backend("ada-phone", ChosenBy::Member("ada".to_owned())),
        ],
        told: None,
    };

    owe(
        &mut kept,
        &[alert("jellyfin", Severity::Warning)],
        &BTreeSet::new(),
        NOW,
    );
    let first: Vec<usize> = kept.backends.iter().map(|one| one.owed.len()).collect();
    owe(
        &mut kept,
        &[
            alert("jellyfin", Severity::Warning),
            alert("sonarr", Severity::Error),
        ],
        &BTreeSet::from([Named::keyed("sonarr")]),
        NOW,
    );

    assert_eq!(first, [0, 0]);
    let owing: Vec<Vec<(String, bool)>> = kept
        .backends
        .iter()
        .map(|one| {
            one.owed
                .iter()
                .map(|owed| (owed.summary.as_str().to_owned(), owed.urgent))
                .collect()
        })
        .collect();
    assert_eq!(owing.len(), 2);
    assert!(
        matches!(owing.first().map(Vec::as_slice), Some([(summary, true)]) if summary.starts_with("sonarr: A service has stopped")),
        "{owing:?}"
    );
    assert_eq!(owing.get(1).map(Vec::len), Some(0));
}

#[test]
fn a_back_end_owes_no_more_than_its_most_and_a_held_one_is_never_due() {
    let mut kept = Kept {
        backends: vec![backend("home", ChosenBy::Operator)],
        told: Some(Vec::new()),
    };
    let many: Vec<Alert> = (0..60)
        .map(|at| alert(&format!("service-{at}"), Severity::Warning))
        .collect();

    owe(&mut kept, &many, &BTreeSet::new(), NOW);

    let Some(mut home) = kept.backends.first().cloned() else {
        unreachable!("one back-end is kept")
    };
    assert_eq!(home.owed.len(), super::MOST_OWED);
    assert!(is_due(&home, NOW));
    if let Some(first) = home.owed.first_mut() {
        first.next = Some(NOW + 60);
    }
    assert!(!is_due(&home, NOW));
    assert!(is_due(&home, NOW + 60));
    home.proof = BackendProof::Held("refused".to_owned());
    assert!(!is_due(&home, NOW + 60));
}

#[test]
fn a_failed_delivery_is_tried_again_on_its_schedule_and_then_stands_failed() {
    let mut home = backend("home", ChosenBy::Operator);
    home.owed = vec![owed("first"), owed("second")];
    let failed = DeliveryOutcome::Failed("503 busy".to_owned());

    let sent = first(&home);
    settled(&mut home, &sent, &failed, false, NOW);
    assert_eq!(first(&home).next, Some(NOW + 60));
    assert_eq!(
        home.retry.as_ref().map(|retry| (retry.attempt, retry.of)),
        Some((2, 3))
    );

    let sent = first(&home);
    settled(&mut home, &sent, &failed, false, NOW + 60);
    assert_eq!(first(&home).next, Some(NOW + 60 + 300));

    let sent = first(&home);
    settled(&mut home, &sent, &failed, false, NOW + 400);
    assert_eq!(home.owed.len(), 1);
    assert_eq!(first(&home).summary.as_str(), "second");
    assert_eq!(home.retry, None);
    assert_eq!(home.failures.len(), 3);

    let sent = first(&home);
    settled(
        &mut home,
        &sent,
        &DeliveryOutcome::Confirmed,
        false,
        NOW + 500,
    );
    assert!(home.owed.is_empty());
    assert!(home.failures.is_empty());
    assert_eq!(
        home.last.map(|last| last.outcome),
        Some(DeliveryOutcome::Confirmed)
    );
}

#[test]
fn a_refused_secret_holds_the_back_end_and_keeps_what_it_owes() {
    let mut home = backend("home", ChosenBy::Operator);
    home.owed = vec![owed("first")];
    let sent = first(&home);

    settled(
        &mut home,
        &sent,
        &DeliveryOutcome::Failed("403".to_owned()),
        true,
        NOW,
    );

    assert!(matches!(home.proof, BackendProof::Held(_)));
    assert_eq!(home.owed, vec![sent]);
    assert_eq!(first(&home).attempts, 0);
}

#[test]
fn a_message_sent_but_not_seen_is_delivered_and_one_no_longer_first_is_left_alone() {
    let mut home = backend("home", ChosenBy::Operator);
    home.owed = vec![owed("first")];
    let elsewhere = owed("not this one");

    settled(&mut home, &elsewhere, &DeliveryOutcome::Sent, false, NOW);
    assert_eq!(home.owed.len(), 1);
    let sent = first(&home);
    settled(&mut home, &sent, &DeliveryOutcome::Sent, false, NOW);
    assert!(home.owed.is_empty());
}

fn machine(name: &str, http: Arc<Fake>) -> Arc<Ctx> {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named(name);
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(dir.join("config"));
    Arc::new(
        crate::test_support::a_context()
            .holding(dir_scratch)
            .settings(Settings {
                env_file: Some(dir.join("config").join(".env")),
                stack_dir: Some(dir.join("data").join("stack")),
                ..Settings::default()
            })
            .build()
            .with_http(http as Arc<dyn Http>),
    )
}

#[tokio::test]
async fn a_new_alert_is_delivered_to_a_configured_back_end_and_confirmed_in_its_topic() {
    let http = Fake::by_route(vec![
        (
            Method::Get,
            "/stack/json",
            Answer::reply(200, "{\"id\":\"m7\"}\n"),
        ),
        (
            Method::Post,
            "/stack",
            Answer::reply(200, "{\"id\":\"m7\"}"),
        ),
    ]);
    let ctx = machine("notify-fanned", Arc::clone(&http));
    let fanning = Fanning::default();
    assert!(!any_configured(&ctx));
    let _ = asked(
        &ctx,
        Asked::Add(Box::new(Adding {
            id: "home".to_owned(),
            kind: BackendKind::Ntfy,
            url: "http://ntfy.home".to_owned(),
            topic: Some("stack".to_owned()),
            token: None,
            reader: None,
            hosted: false,
            attempts: None,
            delays: None,
        })),
    )
    .await;
    assert!(any_configured(&ctx));

    fanning.owing(&ctx, &[]);
    fanning.owing(&ctx, &[alert("jellyfin", Severity::Error)]);
    let mut last = None;
    for _ in 0..100 {
        last = backends::at(&ctx)
            .and_then(|path| backends::kept(&path).ok())
            .and_then(|kept| kept.backends.into_iter().next())
            .and_then(|one| one.last);
        if last.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    assert_eq!(
        last.map(|one| one.outcome),
        Some(DeliveryOutcome::Confirmed)
    );
    let posted = http
        .requests()
        .into_iter()
        .filter(|one| one.method == Method::Post)
        .count();
    assert_eq!(posted, 1);
}

#[tokio::test]
async fn a_member_is_told_only_that_something_is_ready_and_only_on_what_they_chose() {
    let ctx = machine("notify-ready", Fake::always(Answer::reply(500, "")));
    let offered = |id: &str, receivers: &[&str]| Backend {
        members: Some("Phones".to_owned()),
        receivers: receivers.iter().map(|one| (*one).to_owned()).collect(),
        ..backend(id, ChosenBy::Operator)
    };
    let Some(path) = backends::at(&ctx) else {
        unreachable!("the machine keeps its files somewhere")
    };
    let _ = backends::changed(&path, &mut |kept: &mut Kept| {
        kept.backends = vec![
            offered("phones", &["ada"]),
            offered("tablets", &["bo"]),
            backend("operator", ChosenBy::Operator),
        ];
        Ok(())
    });

    super::ready(&ctx, "ada");

    let kept = backends::kept(&path).unwrap_or_default();
    let owing: Vec<(String, Vec<(Notification, String)>)> = kept
        .backends
        .iter()
        .map(|one| {
            (
                one.id.clone(),
                one.owed
                    .iter()
                    .map(|owed| (owed.kind, owed.summary.as_str().to_owned()))
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        owing,
        [
            (
                "phones".to_owned(),
                vec![(Notification::Ready, super::READY.to_owned())]
            ),
            ("tablets".to_owned(), Vec::new()),
            ("operator".to_owned(), Vec::new()),
        ]
    );
    let mut stack = kept;
    stack.told = Some(Vec::new());
    owe(
        &mut stack,
        &[alert("jellyfin", Severity::Error)],
        &BTreeSet::new(),
        NOW,
    );
    let told: Vec<usize> = stack.backends.iter().map(|one| one.owed.len()).collect();
    assert_eq!(told, [1, 0, 1]);
}

fn keeping(ctx: &Ctx, one: &Backend) -> std::path::PathBuf {
    let path = backends::at(ctx).unwrap_or_default();
    let kept = backends::changed(&path, &mut |kept: &mut Kept| {
        kept.backends = vec![one.clone()];
        Ok(())
    });
    assert!(kept.is_ok());
    path
}

#[tokio::test]
async fn a_delivery_under_way_to_a_back_end_is_not_started_again() {
    let http = Fake::always(Answer::reply(500, ""));
    let ctx = machine("notify-under-way", Arc::clone(&http));
    let path = keeping(
        &ctx,
        &Backend {
            owed: vec![owed("jellyfin stopped")],
            ..backend("home", ChosenBy::Operator)
        },
    );
    let fanning = Fanning::default();
    let marked = fanning
        .delivering
        .lock()
        .is_ok_and(|mut delivering| delivering.insert("home".to_owned()));
    assert!(marked);

    fanning.delivering_to(&ctx, &path, "home".to_owned());
    tokio::task::yield_now().await;

    assert!(http.requests().is_empty());
    let attempts = backends::kept(&path)
        .ok()
        .and_then(|kept| kept.backends.first().map(|one| first(one).attempts));
    assert_eq!(attempts, Some(0));
}

#[tokio::test]
async fn a_failed_delivery_stops_and_waits_for_its_next_attempt() {
    let http = Fake::always(Answer::reply(500, "down"));
    let ctx = machine("notify-failing", Arc::clone(&http));
    let path = keeping(
        &ctx,
        &Backend {
            owed: vec![owed("first"), owed("second")],
            ..backend("home", ChosenBy::Operator)
        },
    );

    super::delivered(&ctx, &path, "home").await;

    let home = backends::kept(&path)
        .ok()
        .and_then(|kept| kept.backends.into_iter().next());
    assert!(matches!(
        home.as_ref()
            .and_then(|one| one.last.as_ref())
            .map(|last| &last.outcome),
        Some(DeliveryOutcome::Failed(_))
    ));
    assert_eq!(home.map(|one| one.owed.len()), Some(2));
    assert_eq!(http.requests().len(), 1);
    assert_eq!(
        crate::notify::reading::report(&ctx)
            .ok()
            .map(|report| report.state),
        Some(crate::model::NotifyState::Unreachable)
    );
}

#[tokio::test]
async fn a_record_that_cannot_be_read_delivers_nothing() {
    let http = Fake::always(Answer::reply(200, ""));
    let ctx = machine("notify-unreadable-fan", Arc::clone(&http));
    let path = backends::at(&ctx).unwrap_or_default();
    assert!(std::fs::write(&path, "{ not a record").is_ok());

    super::delivered(&ctx, &path, "home").await;

    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn with_no_back_end_configured_nothing_is_owed_or_written() {
    let http = Fake::always(Answer::reply(200, ""));
    let ctx = machine("notify-unconfigured-fan", Arc::clone(&http));
    let path = backends::at(&ctx).unwrap_or_default();

    Fanning::default().owing(&ctx, &[alert("jellyfin", Severity::Error)]);
    let arrived = Outside::written("something you asked for arrived");
    super::owe_now(&ctx, Notification::Completion, &arrived, false);
    super::ready(&ctx, "ada");

    assert!(!path.exists());
    assert!(http.requests().is_empty());
}

/// An alert sent long after it was raised says when it happened, and one sent at once does
/// not.
#[test]
fn a_late_alert_carries_the_time_it_happened() {
    let one = Owed {
        at: NOW,
        ..owed("the disk filled up")
    };
    assert_eq!(worded(&one, NOW + LATE - 1), one.summary);
    let happened = std::time::UNIX_EPOCH
        .checked_add(Duration::from_secs(NOW))
        .and_then(crate::instant::written)
        .unwrap_or_default();
    assert!(!happened.is_empty());
    assert_eq!(
        worded(&one, NOW + 6 * 60 * 60).as_str(),
        format!("the disk filled up\nThis happened at {happened}")
    );
}

/// What is owed while no console runs is sent by the next one with the time it happened,
/// however the back-end shows a message.
#[tokio::test]
async fn an_alert_owed_while_no_console_ran_is_sent_by_the_next_with_its_time() {
    let http = Fake::by_route(vec![(Method::Post, "/stack", Answer::reply(200, "{}"))]);
    let ctx = machine("notify-late", Arc::clone(&http));
    let mut one = backend("home", ChosenBy::Operator);
    one.owed = vec![Owed {
        at: super::super::now(&ctx).saturating_sub(LATE * 30),
        ..owed("the disk filled up")
    }];
    let path = keeping(&ctx, &one);

    super::delivered(&ctx, &path, "home").await;

    let posted: Vec<String> = http
        .requests()
        .into_iter()
        .filter(|one| one.method == Method::Post)
        .filter_map(|one| one.body)
        .collect();
    assert_eq!(posted.len(), 1);
    assert!(posted
        .iter()
        .all(|body| body.starts_with("the disk filled up\nThis happened at ")));
}
