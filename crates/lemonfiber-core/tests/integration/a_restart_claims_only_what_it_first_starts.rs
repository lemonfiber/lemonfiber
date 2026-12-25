//! A restart takes what it addressed through the first-start routine: a service it
//! restarts that nothing holds back and nothing owes a proof asks no claim, and a service
//! held back that was already running is not one it first started.
//!
//! From here rather than from a `#[cfg(test)]` module because the restart is `async`, and
//! an async path exercised only in-crate has its coverage counted from the copy that never
//! ran.

use std::sync::Arc;
use std::time::Duration;

use lemonfiber_core::app::{dispatch, Command, Ctx, Outcome, Restarting};
use lemonfiber_core::config::{Protocols, Settings};
use lemonfiber_core::model::{FirstStart, LifecycleReport};
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_fixtures::files::Files;
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::Reporting;

/// The services the `dl` form declares: the two download clients and the tunnel, the
/// tunnel and the client behind it held back while nothing is entered.
const DOWNLOADING: [&str; 3] = ["sabnzbd", "gluetun", "qbittorrent"];

/// A context whose engine runs every one of the form's services, against the stack this
/// repository carries, with its own environment file under `name`.
fn ctx(name: &str) -> Ctx {
    let env = Scratch::unmade(&format!("restart-{name}")).within(".env");
    lemonfiber_testing::a_context()
        .engine(Arc::new(Reporting::holding(
            &DOWNLOADING,
            Lifecycle::Running,
            Health::Healthy,
        )))
        .filesystem(Files::empty())
        .images(Pulled::holding(Vec::new()))
        .settings(Settings {
            protocols: Protocols::both(),
            env_file: Some(env.to_path_buf()),
            ..Settings::default()
        })
        .holding(env)
        .build()
        .with_http(Fake::silent())
        .with_patience(Duration::ZERO)
}

/// What restarting `services` of the `dl` form on `ctx` reported.
async fn restarted(ctx: &Ctx, services: &[&str]) -> Option<LifecycleReport> {
    let restart = Restarting {
        forms: vec!["dl".to_owned()],
        services: services.iter().map(|one| (*one).to_owned()).collect(),
        offer: None,
    };
    match dispatch(Command::Restart(restart), ctx).await {
        Ok(Outcome::Lifecycle(report)) => Some(*report),
        _ => None,
    }
}

#[tokio::test(start_paused = true)]
async fn a_restart_of_a_service_nothing_holds_back_asks_no_claim() {
    let report = restarted(&ctx("ran"), &["sabnzbd"]).await;

    assert_eq!(
        report.as_ref().map(|one| one.action.as_str()),
        Some("restart")
    );
    assert_eq!(report.map(|one| one.first), Some(FirstStart::default()));
}

#[tokio::test(start_paused = true)]
async fn a_rehearsed_restart_of_a_service_nothing_holds_back_names_no_claim() {
    let report = restarted(&ctx("rehearsed").rehearsing(), &["sabnzbd"]).await;

    assert_eq!(
        report.as_ref().map(|one| one.action.as_str()),
        Some("restart")
    );
    assert_eq!(report.map(|one| one.first), Some(FirstStart::default()));
}
