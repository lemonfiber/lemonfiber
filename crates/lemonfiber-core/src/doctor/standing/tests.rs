use std::sync::Arc;
use std::time::Duration;

use super::{verdict, StandingCheck, CHECK};
use crate::docker::{Criticality, Service, State};
use crate::doctor::{Category, Check, Verdict};
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::a_context;
use lemonfiber_fixtures::support::Reporting;

fn service(id: &str, state: State) -> Service {
    Service {
        id: id.to_owned(),
        name: format!("The {id}"),
        describes: String::new(),
        profile: "library".to_owned(),
        forms: Vec::new(),
        state,
        criticality: Criticality::Core,
        depends_on: Vec::new(),
        exit: None,
        own: None,
    }
}

/// **A service that does not stay up is a failure that names it**, with what the disk says;
/// one whose own check fails is a warning.
#[test]
fn a_service_that_does_not_stay_up_is_named() {
    let services = [
        service("server", State::CrashLooping),
        service("reader", State::Failed),
        service("music", State::Unhealthy),
        service("proxy", State::Healthy),
    ];

    let found = verdict(Some(&services), Some("only 1 GiB is free at /srv"));

    let Verdict::Fail(said) = &found else {
        unreachable!("{found:?}")
    };
    assert_eq!(
        said.summary,
        "The server keeps restarting; The reader failed and is not running"
    );
    assert!(said.meaning.contains("only 1 GiB is free at /srv"));
    assert!(said
        .remedies
        .iter()
        .any(|remedy| remedy.detail.as_deref() == Some("lemonfiber logs server")));

    let unwell = verdict(Some(&services[2..]), None);
    assert!(
        matches!(&unwell, Verdict::Warn(said) if said.summary.starts_with("The music:")),
        "{unwell:?}"
    );
}

/// A stack that is off and an engine that does not answer are neither well nor down.
#[test]
fn a_stack_that_is_off_and_one_that_cannot_be_read_are_told_apart_from_a_well_one() {
    let off = [
        service("server", State::Stopped),
        service("reader", State::Absent),
    ];

    assert!(matches!(verdict(Some(&off), None), Verdict::Skipped { .. }));
    assert!(matches!(verdict(None, None), Verdict::Unverified { .. }));
    assert!(matches!(
        verdict(Some(&[service("server", State::Running)]), None),
        Verdict::Pass { .. }
    ));
}

/// What a check of an engine holding the indexer in this state finds.
async fn found(lifecycle: Lifecycle, health: Health) -> Option<Verdict> {
    let ctx = a_context()
        .engine(Arc::new(Reporting::holding(
            &["prowlarr"],
            lifecycle,
            health,
        )))
        .build();
    let check = StandingCheck {
        ctx,
        again: Duration::ZERO,
    };
    assert_eq!(check.category(), Category::Services);
    let mut findings = check.run().await;
    let one = findings.pop().filter(|one| one.check == CHECK);
    assert!(findings.is_empty());
    one.map(|one| one.verdict)
}

#[tokio::test]
async fn the_engine_is_asked_how_each_service_stands() {
    assert!(matches!(
        found(Lifecycle::Restarting, Health::None).await,
        Some(Verdict::Fail(_))
    ));
    assert!(matches!(
        found(Lifecycle::Running, Health::Starting).await,
        Some(Verdict::Pass { .. })
    ));
}
