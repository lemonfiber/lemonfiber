//! A start waits on no service the stack holds back until the operator gives what it needs
//! to start, nor on one that runs through it, and names each the stack holds back, with what
//! it waits for, beside the services rather than among them.
//!
//! From here rather than from a `#[cfg(test)]` module because the start is `async`, and an
//! async path exercised only in-crate has its coverage counted from the copy that never ran.
//!
//! The case a substitutes run found: a form holding a service that waits for a setting only
//! the operator gives started everything else, then waited the whole budget on the one it
//! held back and refused, naming it as a service the engine held no container for.

use std::sync::Arc;
use std::time::Duration;

use lemonfiber_core::app::{dispatch, Command, Ctx, Outcome};
use lemonfiber_core::config::{Protocols, Settings};
use lemonfiber_core::error::codes::stack::SERVICE_WAITING;
use lemonfiber_core::model::Wanted;
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::ports::Narrator;
use lemonfiber_core::stack::closure::resolve;
use lemonfiber_fixtures::files::Files;
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::ports::Following;
use lemonfiber_fixtures::support::{spoke, Keyed, Reporting};
use lemonfiber_manifest::Manifest;

/// The form running the download clients, among them the tunnel, which waits for the
/// provider only the operator names, and the torrent client, which runs through it.
const FORM: &str = "dl";

/// The services of the form held back while nothing is recorded: the tunnel, and the
/// client running through it.
const HELD: [&str; 2] = ["gluetun", "qbittorrent"];

/// Every service the stack holds back while nothing is recorded, in the form or not: the
/// form's own, and the private tracker, which waits for the announce URL only the operator
/// names.
const WAITING: [&str; 3] = ["gluetun", "qbittorrent", "trackarr"];

/// Every service the form holds, as the stack this build carries resolves it.
fn holds() -> Vec<String> {
    Manifest::from_toml(lemonfiber_bundled::STACK)
        .ok()
        .and_then(|manifest| resolve(&manifest, &[FORM.to_owned()], Protocols::both()).ok())
        .map(|plan| plan.services)
        .unwrap_or_default()
}

/// A context whose engine holds a healthy container for each of `running` and none for
/// anything else, nothing recorded and nothing entered, with the budget a real start is
/// given.
fn ctx(running: &[&str]) -> Ctx {
    lemonfiber_testing::a_context()
        .runner(Keyed::answering(vec![("rm", Ok(spoke("")))], Ok(spoke(""))))
        .engine(Arc::new(Reporting::holding(
            running,
            Lifecycle::Running,
            Health::Healthy,
        )))
        .clock(Following::started())
        .filesystem(Files::empty())
        .images(lemonfiber_fixtures::pulled::Pulled::holding(Vec::new()))
        .settings(Settings {
            protocols: Protocols::both(),
            ..Settings::default()
        })
        .build()
        .with_patience(Duration::from_secs(180))
}

#[tokio::test(start_paused = true)]
async fn a_start_waits_on_no_service_held_back_and_names_each_with_what_it_waits_for() {
    let holds = holds();
    assert!(
        HELD.iter().all(|held| holds.iter().any(|id| id == held)) && holds.len() > HELD.len(),
        "the form holds the services held back and more: {holds:?}"
    );
    let running: Vec<&str> = holds
        .iter()
        .map(String::as_str)
        .filter(|id| !HELD.contains(id))
        .collect();
    let heard = Arc::new(Heard::default());
    let ctx = ctx(&running).with_narrator(Arc::clone(&heard) as Arc<dyn Narrator>);

    let up = Command::Up {
        forms: vec![FORM.to_owned()],
        offer: None,
    };
    let report = match dispatch(up, &ctx).await {
        Ok(Outcome::Lifecycle(report)) => report,
        other => unreachable!("the start settled on what it started: {other:?}"),
    };
    let mut waiting: Vec<&str> = report
        .waiting
        .iter()
        .map(|one| one.service.as_str())
        .collect();
    waiting.sort_unstable();
    assert_eq!(waiting, WAITING, "{:?}", report.waiting);
    assert!(
        report
            .waiting
            .iter()
            .filter(|one| one.service == "gluetun")
            .flat_map(|one| &one.wants)
            .any(|want| matches!(want, Wanted::Setting { setting, .. } if setting == "gluetun:provider")),
        "{:?}",
        report.waiting
    );
    assert!(
        report.waiting.iter().any(|one| one.service == "qbittorrent"
            && one.wants
                == [Wanted::Service {
                    service: "gluetun".to_owned()
                }]),
        "{:?}",
        report.waiting
    );
    assert!(
        report
            .waiting
            .iter()
            .filter(|one| one.service == "trackarr")
            .flat_map(|one| &one.wants)
            .any(|want| matches!(want, Wanted::Setting { setting, .. } if setting == "trackarr:announce-url")),
        "{:?}",
        report.waiting
    );
    assert!(
        !report.services.is_empty()
            && report
                .services
                .iter()
                .all(|service| !WAITING.contains(&service.id.as_str())),
        "a service held back is not among the services: {:?}",
        report.services
    );
    let said = heard.said();
    assert!(
        !said.iter().any(|line| line.starts_with("Still starting")),
        "nothing was waited on: {said:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_start_naming_a_service_held_back_is_refused_naming_what_it_waits_for() {
    let ctx = ctx(&[]);

    let refused = dispatch(
        Command::Start {
            forms: vec![FORM.to_owned()],
            services: vec!["qbittorrent".to_owned()],
        },
        &ctx,
    )
    .await
    .err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(SERVICE_WAITING)
    );
    assert_eq!(
        refused.and_then(|problem| problem.detail).as_deref(),
        Some("qbittorrent waits for gluetun, which it runs through")
    );
}
