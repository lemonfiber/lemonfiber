//! A part a choice of filler took out of its form, whose stopped container the engine keeps.

use std::sync::Arc;
use std::time::Duration;

use crate::app::Ctx;
use crate::docker::Condition;
use crate::model::LifecycleReport;
use crate::ports::docker::{Health, Lifecycle};
use crate::stack::compose::Action;
use crate::test_support::{a_context, spoke, Reporting, Scripted};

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
    let before = crate::app::Containers::default();

    let started = crate::app::started(&ctx, &["search".to_owned()], &[], (Some(1), &before)).await;

    let report = started.unwrap_or_else(|why| unreachable!("the start answers: {why:?}"));
    assert_eq!(report.condition, Some(Condition::Active));
    assert!(!names_one(&report, &taken_out), "{:?}", report.services);
}
