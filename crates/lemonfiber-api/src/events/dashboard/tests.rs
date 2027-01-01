use std::sync::Arc;

use lemonfiber_core::alert::{Alert, Moment};
use lemonfiber_core::model::kind;
use lemonfiber_error::codes::play::SERVER_SILENT;
use lemonfiber_error::{Problem, Remedy, Severity};

use super::{Dashboard, alerted, playing, said_of};

/// One alert about `check`, at its `recurrence`, going `moment`'s way.
fn an_alert(check: &str, recurrence: u32, moment: Moment) -> Alert {
    Alert {
        id: Some(Alert::named(check, recurrence)),
        check: check.to_owned(),
        kind: "service.down".to_owned(),
        notification: lemonfiber_core::alert::Notification::Problem,
        moment,
        severity: Severity::Critical,
        summary: format!("{check} stopped"),
        meaning: "nothing is downloading".to_owned(),
        remedies: vec![Remedy::new("start it again")],
        affected: vec![check.to_owned()],
        exit: None,
    }
}

fn a_dashboard() -> Dashboard {
    Dashboard::against(Arc::new(lemonfiber_testing::a_context().build()))
}

/// The identity and direction of each thing said, in the order it was said, as a client
/// reads them off the wire.
fn named(said: &[crate::events::wire::Rendered]) -> Vec<String> {
    said.iter()
        .map(|one| {
            let framed = crate::events::wire::Event::placed("1".to_owned(), one.clone()).framed();
            assert!(framed.contains(&format!("event: {}\n", kind::ALERT.as_str())));
            let data: String = framed
                .lines()
                .filter_map(|line| line.strip_prefix("data: "))
                .collect();
            serde_json::from_str::<serde_json::Value>(&data)
                .ok()
                .and_then(|envelope| {
                    let data = envelope.get("data")?;
                    Some(format!(
                        "{} {}",
                        data.get("id")?.as_str()?,
                        data.get("moment")?.as_str()?
                    ))
                })
                .unwrap_or_default()
        })
        .collect()
}

/// What the list carried when the run began was said before anybody here listened, so
/// the first gather says none of it.
#[tokio::test]
async fn the_alerts_already_carried_when_the_run_began_are_not_said() {
    let dashboard = a_dashboard();
    let said = alerted(&dashboard, &[an_alert("sonarr", 1, Moment::Onset)]).await;
    assert!(said.is_empty());
}

/// An alert that starts is said, its resolution is said under the same identity, and the
/// next time the same thing goes wrong is said under a new one — each once.
#[tokio::test]
async fn an_onset_and_its_resolution_are_said_once_each_under_one_identity() {
    let dashboard = a_dashboard();
    let onset = an_alert("sonarr", 1, Moment::Onset);
    let resolved = an_alert("sonarr", 1, Moment::Resolved);
    let again = an_alert("sonarr", 2, Moment::Onset);
    let _ = alerted(&dashboard, &[]).await;

    let first = alerted(&dashboard, std::slice::from_ref(&onset)).await;
    let unchanged = alerted(&dashboard, std::slice::from_ref(&onset)).await;
    let second = alerted(&dashboard, &[resolved.clone(), onset.clone()]).await;
    let third = alerted(&dashboard, &[again, resolved, onset]).await;

    assert_eq!(named(&first), ["sonarr#1 onset"]);
    assert!(unchanged.is_empty(), "an alert already said was said again");
    assert_eq!(named(&second), ["sonarr#1 resolved"]);
    assert_eq!(named(&third), ["sonarr#2 onset"]);
}

/// Several new at once are said oldest first, which is the order they happened in; the
/// list carries them newest first.
#[tokio::test]
async fn several_new_at_once_are_said_in_the_order_they_happened() {
    let dashboard = a_dashboard();
    let _ = alerted(&dashboard, &[]).await;
    let said = alerted(
        &dashboard,
        &[
            an_alert("radarr", 1, Moment::Onset),
            an_alert("sonarr", 1, Moment::Onset),
        ],
    )
    .await;
    assert_eq!(named(&said), ["sonarr#1 onset", "radarr#1 onset"]);
}

/// An alert recorded before alerts carried an identity has nothing to be told apart by,
/// so it is never said as one happening.
#[tokio::test]
async fn an_alert_with_no_identity_is_never_said_as_happening() {
    let dashboard = a_dashboard();
    let _ = alerted(&dashboard, &[]).await;
    let unnamed = Alert {
        id: None,
        ..an_alert("sonarr", 1, Moment::Onset)
    };
    assert!(alerted(&dashboard, &[unnamed]).await.is_empty());
}

/// What is playing is said to a listener that has just arrived, and is not read again
/// before its pace comes round.
/// A gather that answers no dashboard says nothing of the dashboard, its news or its alerts.
#[tokio::test]
async fn a_gather_answering_no_dashboard_says_nothing_of_one() {
    let refused = Problem::new(SERVER_SILENT, "silent", "silent", Remedy::new("wait"));
    assert!(
        said_of(&a_dashboard(), Err(Box::new(refused)), true)
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn what_is_playing_is_said_on_arrival_and_at_its_pace() {
    let dashboard = a_dashboard();
    let first = playing(&dashboard, true).await;
    assert_eq!(first.map(|said| said.kind()), Some(kind::PLAYING));
    assert_eq!(playing(&dashboard, false).await, None);
    assert!(
        playing(&dashboard, true).await.is_some(),
        "a new listener is told again"
    );
}

/// Read again at its pace and unchanged, it is not said again.
#[tokio::test]
async fn what_is_playing_unchanged_is_not_said_again() {
    let dashboard = a_dashboard();
    let _ = playing(&dashboard, true).await;
    dashboard.playing.lock().await.0 = None;
    assert_eq!(playing(&dashboard, false).await, None);
}

/// A dashboard with no phone waiting to be woken is not gathered for nobody, alone or
/// beside the other sources.
#[tokio::test]
async fn with_no_phone_waiting_nothing_is_gathered_for_nobody() {
    use crate::events::extending::Together;
    use crate::events::live::Gathers as _;
    assert!(!a_dashboard().wanted_unheard().await);
    let ctx = Arc::new(lemonfiber_testing::a_context().build());
    assert!(!Together::in_a_run(&ctx).wanted_unheard().await);
}

/// A dashboard whose engine is slower than the first wave hands what the rest answered
/// over early, as a dashboard of its own, and says the whole of it once gathered.
#[tokio::test(start_paused = true)]
async fn a_slow_engine_hands_the_rest_of_the_dashboard_over_early() {
    use crate::events::live::{Early, Gathers as _};
    let engine = lemonfiber_fixtures::support::Slowed {
        engine: lemonfiber_fixtures::support::Reporting::default(),
        listing: std::time::Duration::from_secs(30),
        inside: std::time::Duration::ZERO,
    };
    let dashboard = Dashboard::against(Arc::new(
        lemonfiber_testing::a_context()
            .engine(Arc::new(engine))
            .build(),
    ));
    let (early, mut heard) = Early::channel();

    let said = dashboard.waves(true, &early).await;

    let first = heard
        .try_recv()
        .map(|one| one.said().to_owned())
        .unwrap_or_default();
    assert!(first.contains(kind::DASHBOARD.as_str()), "{first}");
    assert!(
        said.iter()
            .any(|one| one.said().contains(kind::DASHBOARD.as_str()))
    );
}
