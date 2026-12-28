//! A stack that declares an exporter for a service no form started here holds.

use std::sync::Arc;

use super::super::{answered, targets, MetricsAction};
use crate::app::Ctx;
use crate::autostart::run::{load, save};
use crate::config::{Protocols, Settings};
use crate::error::codes::metrics::NO_SUCH_DASHBOARD;
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::{a_context, Reporting};

/// The service the bundled stack declares an exporter for that only `auto` and `full` hold.
const UNPACKERR: &str = "unpackerr";

/// A machine with every bundled part installed that last started `form`.
fn started(name: &str, form: &str) -> Ctx {
    let dir = crate::app::fixtures::scratch(name);
    let _ = std::fs::remove_dir_all(dir.to_path_buf());
    let settings = Settings {
        env_file: Some(dir.join(".env")),
        protocols: Protocols::both(),
        ..Settings::default()
    };
    let engine = Reporting::holding(&[], Lifecycle::Running, Health::Healthy);
    let ctx = a_context()
        .holding(dir)
        .engine(Arc::new(engine))
        .settings(settings)
        .build();
    crate::test_support::adapted::parts_recorded(&ctx);
    let mut returning = load(&ctx);
    returning.started(&[form.to_owned()]);
    save(&ctx, &returning);
    ctx
}

/// Every service the metrics say anything of.
async fn measured(ctx: &Ctx) -> Vec<String> {
    let targets = targets::of(ctx).await;
    assert!(targets.is_ok(), "{targets:?}");
    let targets = targets.unwrap_or_default();
    targets
        .scraped
        .into_iter()
        .map(|target| target.service)
        .chain(targets.unmonitored)
        .collect()
}

#[tokio::test]
async fn a_service_no_started_form_holds_is_neither_scraped_nor_said_unmonitored() {
    let library = measured(&started("metrics-library", "library")).await;
    for service in [UNPACKERR, "sonarr", "radarr"] {
        assert!(!library.iter().any(|one| one == service), "{library:?}");
    }
    assert!(!library.is_empty());

    let auto = measured(&started("metrics-auto", "auto")).await;
    for service in [UNPACKERR, "sonarr"] {
        assert!(auto.iter().any(|one| one == service), "{auto:?}");
    }
}

#[tokio::test]
async fn a_dashboard_of_a_service_never_started_here_is_refused_saying_so() {
    let ctx = started("metrics-unstarted", "library");
    let asked = |name: &str| MetricsAction::Dashboard {
        name: name.to_owned(),
        range: None,
    };
    for (name, said) in [
        (UNPACKERR, "unpackerr has not been started here"),
        ("nothing", "no dashboard is named nothing"),
    ] {
        let refused = answered(&ctx, asked(name)).await.err();
        assert!(
            refused.as_ref().is_some_and(
                |problem| problem.code == NO_SUCH_DASHBOARD && problem.summary.contains(said)
            ),
            "{refused:?}"
        );
    }
}
