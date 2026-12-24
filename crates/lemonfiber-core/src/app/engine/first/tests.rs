use std::sync::Arc;

use lemonfiber_fixtures::support::Recording;

use super::super::recreated::Containers;
use super::{carried, ran, refused, started};
use crate::app::Ctx;
use crate::error::codes::life::UNCLAIMED_STOPPED;
use crate::error::{Problem, Remedy};
use crate::model::{FirstStart, Unclaimed, Unstopped};
use crate::ports::process::Output;

/// A first start that could not claim `service` through `adapter`, for `why`.
fn unclaimed(service: &str, adapter: &str, why: &str) -> FirstStart {
    FirstStart {
        unclaimed: vec![Unclaimed {
            service: service.to_owned(),
            adapter: Some(adapter.to_owned()),
            why: why.to_owned(),
        }],
        ..FirstStart::default()
    }
}

#[test]
fn a_first_start_that_claimed_everything_it_started_refuses_nothing() {
    assert!(refused(&FirstStart::default()).is_ok());
}

#[test]
fn a_part_left_unclaimed_refuses_naming_it_its_adapter_and_why() {
    let problem = refused(&unclaimed(
        "trackarr",
        "trackarr-adapter",
        "nobody holds it",
    ))
    .err();

    assert_eq!(
        problem.as_ref().map(|one| one.code),
        Some(UNCLAIMED_STOPPED)
    );
    assert_eq!(
        problem.as_ref().map(|one| one.summary.as_str()),
        Some("trackarr could not be claimed when it first started, so it was stopped again")
    );
    assert_eq!(
        problem.and_then(|one| one.detail),
        Some("trackarr, claimed through trackarr-adapter: nobody holds it".to_owned())
    );
}

#[test]
fn a_part_left_unclaimed_that_could_not_be_stopped_is_named_still_running() {
    let mut first = unclaimed("trackarr", "trackarr-adapter", "nobody holds it");
    first.unstopped = vec![Unstopped {
        service: "trackarr".to_owned(),
        because: "the engine is gone".to_owned(),
    }];

    let detail = refused(&first).err().and_then(|one| one.detail);

    assert_eq!(
        detail,
        Some(
            "trackarr, claimed through trackarr-adapter: nobody holds it; trackarr is still \
             running, though it was to be stopped again: the engine is gone"
                .to_owned()
        )
    );
}

/// A context whose record of what is installed cannot be read, beside `env`, its runner
/// recording every command and answering each.
fn unreadable(env: &std::path::Path) -> (Ctx, Arc<Recording>) {
    assert!(std::fs::create_dir_all(env.with_file_name(crate::config::paths::PLUGINS)).is_ok());
    let runner = Arc::new(Recording::answering(Ok(Output {
        status: Some(0),
        stdout: String::new(),
        stderr: String::new(),
    })));
    let ctx = crate::test_support::a_context()
        .runner(runner.clone())
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            ..crate::config::Settings::default()
        })
        .build();
    (ctx, runner)
}

/// Whether `first` left `service` said: stopped again, or named still running.
fn said(first: &FirstStart, runner: &Recording, service: &str) -> bool {
    runner.ran("stop") || first.unstopped.iter().any(|one| one.service == service)
}

#[tokio::test]
async fn a_start_that_cannot_read_what_is_held_back_takes_what_it_started_as_unclaimed() {
    let env = crate::test_support::env_without_password("first-unread-held");
    let (ctx, runner) = unreadable(&env);

    let first = started(&ctx, &Containers::default(), &["trackarr".to_owned()]).await;

    assert_eq!(
        first
            .unclaimed
            .iter()
            .map(|one| (one.service.as_str(), one.adapter.as_deref()))
            .collect::<Vec<_>>(),
        vec![("trackarr", None)]
    );
    assert!(first.unclaimed.iter().all(|one| one
        .why
        .starts_with("whether it is held back could not be read: ")));
    assert!(said(&first, &runner, "trackarr"));
    assert!(refused(&first).is_err());
}

#[tokio::test]
async fn a_claim_that_cannot_read_what_is_installed_takes_each_part_as_unclaimed() {
    let env = crate::test_support::env_without_password("first-unread-installed");
    let (ctx, runner) = unreadable(&env);

    let first = ran(&ctx, &["trackarr".to_owned()]).await;

    assert_eq!(first.unclaimed.len(), 1, "{first:?}");
    assert!(first.unclaimed.iter().all(
        |one| one.adapter.is_none() && one.why.starts_with("who holds it could not be asked: ")
    ));
    assert!(said(&first, &runner, "trackarr"));
}

#[tokio::test]
async fn a_rehearsal_on_a_live_context_asks_and_stops_nothing() {
    let env = crate::test_support::env_without_password("first-rehearsed-live");
    let (ctx, runner) = unreadable(&env);

    let first = super::rehearsed(&ctx, &["trackarr".to_owned()]).await;

    assert!(first.unclaimed.is_empty(), "{first:?}");
    assert!(first.unasked.is_some());
    assert!(!runner.ran("stop"));
}

/// A problem a start ended on before it settled.
fn fell_over() -> Box<Problem> {
    Box::new(
        Problem::new(
            UNCLAIMED_STOPPED,
            "the start fell over",
            "It fell over.",
            Remedy::new("Start it again"),
        )
        .with_detail("it fell over"),
    )
}

#[test]
fn a_start_that_ended_before_it_settled_says_each_part_it_stopped_unclaimed() {
    let first = unclaimed("trackarr", "trackarr-adapter", "nobody holds it");

    assert_eq!(
        carried(fell_over(), &first).detail,
        Some(
            "it fell over; trackarr, claimed through trackarr-adapter: nobody holds it".to_owned()
        )
    );
    assert_eq!(
        carried(fell_over(), &FirstStart::default()).detail,
        Some("it fell over".to_owned())
    );
}
