//! A part a choice of filler took out of its form, whose stopped container the engine keeps.

use std::sync::Arc;
use std::time::Duration;

use crate::app::Ctx;
use crate::docker::Condition;
use crate::error::codes::life::NEVER_SETTLED;
use crate::model::LifecycleReport;
use crate::ports::docker::{Health, Lifecycle};
use crate::stack::compose::Action;
use crate::test_support::{Reporting, Scripted, a_context, spoke};
use lemonfiber_fixtures::support::{Keyed, refused};

/// A machine whose indexer manager was chosen over another, holding everything the `search`
/// form runs healthy and each part taken out of it stopped.
fn chosen_over(place: &str) -> (Ctx, Vec<String>) {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(&format!("taken-out-{place}"));
    let env = scratch.join(".env");
    let _ = std::fs::write(&env, "LEMONFIBER_FILLS=indexer.search=nzbhydra2\n");
    let settings = crate::config::Settings {
        env_file: Some(env),
        stack_dir: Some(scratch.join("stack")),
        ..crate::config::Settings::default()
    };
    let mut ctx = a_context()
        .holding(scratch)
        .runner(Arc::new(Scripted(Ok(spoke("")))))
        .settings(settings)
        .build()
        .with_patience(Duration::ZERO)
        .with_http(lemonfiber_fixtures::http::Fake::silent())
        .with_program(crate::test_support::fencing::alone());
    crate::test_support::every_part_has_run(&ctx);

    let (manifest, plan) = super::super::resolved(&ctx, &["search".to_owned()])
        .unwrap_or_else(|why| unreachable!("the form resolves: {why:?}"));
    let taken_out = crate::app::targets::replaced_parts(&ctx, &manifest);
    let running: Vec<&str> = plan.services.iter().map(String::as_str).collect();
    let stopped: Vec<&str> = taken_out.iter().map(String::as_str).collect();
    ctx.seams.engine = Arc::new(
        Reporting::holding(&running, Lifecycle::Running, Health::Healthy).alongside(
            Reporting::holding(&stopped, Lifecycle::Exited, Health::None),
        ),
    );
    (ctx, taken_out)
}

/// The same machine, on which no start completes.
fn falling_short(mut ctx: Ctx) -> Ctx {
    ctx.seams.runner = Keyed::answering(vec![("up", Ok(refused("no")))], Ok(spoke("")));
    ctx
}

/// Whether `report` names one of `taken_out` among the services it reports.
fn names_one(report: &LifecycleReport, taken_out: &[String]) -> bool {
    report
        .services
        .iter()
        .any(|service| taken_out.contains(&service.id))
}

/// A start of the form waits on nothing it does not start, and counts none of it.
#[tokio::test]
async fn a_start_does_not_wait_on_a_part_taken_out_of_its_form() {
    let (ctx, taken_out) = chosen_over("started");
    assert!(
        taken_out.iter().any(|part| part == "prowlarr"),
        "{taken_out:?}"
    );

    let started = super::super::lifecycle(&ctx, &["search".to_owned()], &Action::Up).await;

    let report = started.unwrap_or_else(|why| unreachable!("the start settles: {why:?}"));
    assert_eq!(report.condition, Some(Condition::Active));
    assert!(!names_one(&report, &taken_out), "{:?}", report.services);
}

/// A start that did not complete reports what it addressed, and nothing taken out.
#[tokio::test]
async fn a_start_that_falls_short_does_not_report_a_part_taken_out_of_its_form() {
    let (ctx, taken_out) = chosen_over("short");
    let ctx = falling_short(ctx);

    let started = super::super::lifecycle(&ctx, &["search".to_owned()], &Action::Up).await;

    let report = started.unwrap_or_else(|why| unreachable!("the start answers: {why:?}"));
    assert_eq!(report.condition, Some(Condition::Active));
    assert!(!names_one(&report, &taken_out), "{:?}", report.services);
}

/// A part taken out of its form that is started by its own name is waited for and reported,
/// as any other service is.
#[tokio::test]
async fn a_part_taken_out_of_its_form_and_started_by_name_is_waited_for() {
    let (ctx, _) = chosen_over("named");
    let prowlarr = vec!["prowlarr".to_owned()];
    let named = Action::Start(prowlarr.clone());

    let waited = super::super::lifecycle(&ctx, &[], &named).await;
    let short = super::super::lifecycle(&falling_short(ctx), &[], &named).await;

    assert_eq!(waited.err().map(|why| why.code), Some(NEVER_SETTLED));
    assert!(
        short
            .as_ref()
            .is_ok_and(|report| names_one(report, &prowlarr)),
        "{short:?}"
    );
}

/// A service started by name does not wait on another that is stopped, which it does not start.
#[tokio::test]
async fn a_service_started_by_name_does_not_wait_on_one_that_is_stopped() {
    let (mut ctx, _) = chosen_over("beside-stopped");
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["nzbhydra2"], Lifecycle::Running, Health::Healthy).alongside(
            Reporting::holding(&["sonarr"], Lifecycle::Exited, Health::None),
        ),
    );

    let started =
        super::super::lifecycle(&ctx, &[], &Action::Start(vec!["nzbhydra2".to_owned()])).await;

    assert_eq!(
        started.as_ref().map(|report| report.condition).ok(),
        Some(Some(Condition::Partial)),
        "{started:?}"
    );
}
