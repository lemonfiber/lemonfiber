//! An event is taken only with the key its service was handed, and told as it happened.

use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::ports::Chance;

use super::{intake, minted, notification, told, Event, Happened};
use crate::alert::Notification;
use crate::app::Ctx;
use crate::config::Settings;
use crate::error::codes::notify::EVENTS_REFUSED;
use crate::error::Severity;
use crate::model::BackendKind;
use crate::notify::backends;
use crate::notify::configuring::{asked, Adding, Asked};
use crate::ports::http::Http;

fn machine(name: &str) -> Ctx {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named(name);
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(dir.join("config"));
    crate::test_support::a_context()
        .holding(dir_scratch)
        .settings(Settings {
            env_file: Some(dir.join("config").join(".env")),
            stack_dir: Some(dir.join("data").join("stack")),
            ..Settings::default()
        })
        .build()
        .with_http(Fake::always(Answer::reply(500, "")) as Arc<dyn Http>)
        .with_random(Arc::new(Chance::cycling()))
}

fn event(happened: Happened, name: &str, reason: Option<&str>) -> Event {
    Event {
        event: happened,
        reference: Some("42".to_owned()),
        name: name.to_owned(),
        reason: reason.map(str::to_owned),
        cleared: false,
    }
}

#[tokio::test]
async fn an_event_is_taken_only_with_the_key_its_service_was_handed_and_owed_to_back_ends() {
    let ctx = machine("notify-events");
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
    let key = minted(&ctx, "sonarr").unwrap_or_default();
    let failed = event(Happened::Failed, "Severance", Some("no release found"));

    let refused = intake(&ctx, "not-the-key", &failed, None).await;
    let taken = intake(&ctx, &key, &failed, None).await;

    assert_eq!(
        refused.err().map(|problem| problem.code),
        Some(EVENTS_REFUSED)
    );
    assert_eq!(taken.ok().as_deref(), Some("sonarr"));
    let owed = backends::at(&ctx)
        .and_then(|path| backends::kept(&path).ok())
        .and_then(|kept| kept.backends.into_iter().next())
        .map(|one| one.owed)
        .unwrap_or_default();
    assert_eq!(
        owed.iter()
            .map(|one| (one.kind, one.summary.as_str().to_owned()))
            .collect::<Vec<_>>(),
        [(
            Notification::Problem,
            "sonarr could not fetch or import a title".to_owned()
        )]
    );
}

#[tokio::test]
async fn a_fresh_key_replaces_the_last_one_handed_out() {
    let ctx = machine("notify-events-rekeyed").with_random(Arc::new(Chance::turning(1)));
    let first = minted(&ctx, "jellyfin").unwrap_or_default();
    let second = minted(&ctx, "jellyfin").unwrap_or_default();
    let added = event(Happened::Added, "Dune", None);

    assert_ne!(first, second);
    assert!(intake(&ctx, &first, &added, None).await.is_err());
    assert!(intake(&ctx, &second, &added, None).await.is_ok());
}

#[test]
fn each_happening_is_told_in_words_at_its_severity() {
    let health = Event {
        cleared: true,
        ..event(Happened::Health, "Indexers are unavailable", None)
    };
    for (happened, expected) in [
        (
            told("sonarr", &event(Happened::Imported, "Severance", None)),
            (
                "import.succeeded",
                Severity::Advisory,
                "sonarr brought a title into the library",
            ),
        ),
        (
            told("jellyfin", &event(Happened::Added, "Dune", None)),
            (
                "import.succeeded",
                Severity::Advisory,
                "jellyfin has a new title in its library",
            ),
        ),
        (
            told("sonarr", &event(Happened::Failed, "Severance", None)),
            (
                "import.failed",
                Severity::Warning,
                "sonarr could not fetch or import a title",
            ),
        ),
        (
            told(
                "sonarr",
                &event(Happened::Health, "Indexers are unavailable", None),
            ),
            (
                "service.health",
                Severity::Warning,
                "sonarr says something is wrong with it; its own page says what",
            ),
        ),
        (
            told("sonarr", &health),
            (
                "service.health",
                Severity::Advisory,
                "sonarr says a problem it had is over",
            ),
        ),
    ] {
        assert_eq!((happened.0, happened.1, happened.2.as_str()), expected);
    }
}

#[test]
fn a_failure_or_a_health_problem_is_a_problem_and_an_arrival_a_completion() {
    for (happened, kind) in [
        (Happened::Failed, Notification::Problem),
        (Happened::Health, Notification::Problem),
        (Happened::Imported, Notification::Completion),
        (Happened::Added, Notification::Completion),
    ] {
        assert_eq!(notification(&event(happened, "Dune", None)), kind);
    }
}

#[test]
fn no_key_is_handed_out_that_could_not_be_minted_or_kept() {
    let keeping_nothing = crate::test_support::a_context().build();
    let drawing_nothing =
        machine("notify-events-unrandom").with_random(Arc::new(Chance::exactly(None)));
    let unwritten = machine("notify-events-unwritten");
    let record = crate::app::targets::beside_env(&unwritten, crate::config::paths::NOTIFY_EVENTS)
        .unwrap_or_default();
    let blocked = crate::test_support::blocking(&record);

    for ctx in [&keeping_nothing, &drawing_nothing, &unwritten] {
        assert!(minted(ctx, "jellyfin").is_err());
    }
    assert!(!record.exists());
    assert!(std::fs::remove_dir_all(blocked).is_ok());
}

#[tokio::test]
async fn an_event_handed_on_through_dispatch_names_the_service_it_came_from() {
    let ctx = machine("notify-events-dispatched");
    let key = minted(&ctx, "sonarr").unwrap_or_default();
    let telling = |presented: &str| {
        crate::app::Command::Surface(crate::app::Surfacing::Told(super::Telling {
            presented: presented.to_owned(),
            event: event(Happened::Added, "Dune", None),
            from: None,
        }))
    };

    let heard = crate::app::dispatch(telling(&key), &ctx).await;
    assert!(
        matches!(heard, Ok(crate::app::Outcome::Surfaced(crate::app::surfacing::Answer::Heard(heard))) if heard.service == "sonarr")
    );
    let refused = crate::app::dispatch(telling("not-the-key"), &ctx).await;
    assert!(refused.is_err_and(|problem| problem.code == EVENTS_REFUSED));
    assert!(!format!("{:?}", telling(&key)).contains(&key));
}

#[test]
fn a_run_with_nowhere_to_keep_keys_has_none_to_name_or_forget() {
    let ctx = crate::test_support::a_context().build();

    assert_eq!(super::keyed(&ctx).ok(), Some(Vec::new()));
    assert!(super::forgotten(&ctx, &["sonarr-adapter"]).is_ok());
}

/// A machine that keeps nothing holds no key to forget.
#[test]
fn a_machine_that_keeps_nothing_forgets_no_key() {
    let ctx = crate::test_support::a_context().build();

    assert_eq!(super::at(&ctx), None);
    assert!(super::forgotten(&ctx, &["sonarr-adapter"]).is_ok());
}
