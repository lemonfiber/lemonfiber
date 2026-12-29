use std::sync::Arc;

use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::Reporting;

use super::{Asked, GuardedCheck};
use crate::doctor::{Category, Check, Verdict};
use crate::error::codes::stack::{GUARD_ALONE, GUARD_AWAITED};
use crate::ports::docker::{Health, Lifecycle};

/// A project with `client` inside the network of `guard`.
const SHARING: &str = "\
services:
  guard:
    image: guard:1
  client:
    image: client:1
    network_mode: service:guard
";

/// A project in which no service runs inside another's network.
const APART: &str = "services:\n  guard:\n    image: guard:1\n";

/// What `asked` finds over `engine` in `project`.
async fn found(name: &str, project: &str, engine: Reporting, asked: Asked) -> Option<Verdict> {
    let dir = Scratch::new(&format!("guarded-{name}"));
    let _ = std::fs::write(dir.join(crate::project::FILE), project);
    let ctx = crate::test_support::a_context()
        .over(crate::test_support::embedded())
        .engine(Arc::new(engine))
        .networks(Networked::none())
        .stack_in(dir)
        .build();
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    let check = GuardedCheck::new(ctx, manifest, asked);
    assert_eq!(check.category(), Category::Services);
    let mut findings = check.run().await;
    assert_eq!(findings.len(), 1);
    let finding = findings.pop()?;
    assert_eq!(
        check.reports().map(|one| one.check),
        Some(finding.check.clone())
    );
    Some(finding.verdict)
}

/// The guard running, and the client as `lifecycle` says.
fn client(lifecycle: Lifecycle) -> Reporting {
    Reporting::holding(&["client"], lifecycle, Health::None).alongside(Reporting::holding(
        &["guard"],
        Lifecycle::Running,
        Health::Healthy,
    ))
}

#[tokio::test]
async fn one_that_waits_for_its_guard_is_named_and_not_as_one_that_keeps_restarting() {
    for (index, lifecycle) in [Lifecycle::Running, Lifecycle::Restarting]
        .into_iter()
        .enumerate()
    {
        let engine = client(lifecycle).saying("client", "fence: not started yet: /init waits");
        let verdict = found(&format!("waits-{index}"), SHARING, engine, Asked::Awaited).await;

        let Some(Verdict::Fail(problem)) = verdict else {
            unreachable!("one that waits is not up, but {verdict:?}");
        };
        assert_eq!(problem.code, GUARD_AWAITED);
        assert_eq!(problem.summary, "Not started yet: client in guard's");
    }
}

#[tokio::test]
async fn one_that_did_not_come_back_is_named_and_one_that_was_stopped_is_not() {
    for (name, engine, down) in [
        ("fell", client(Lifecycle::Exited).exiting(128), true),
        ("created", client(Lifecycle::Created), true),
        ("ended", client(Lifecycle::Exited).exiting(0), false),
        ("paused", client(Lifecycle::Paused), false),
        ("up", client(Lifecycle::Running), false),
    ] {
        match found(name, SHARING, engine, Asked::Awaited).await {
            Some(Verdict::Fail(problem)) if down => {
                assert_eq!(problem.summary, "Down: client in guard's", "{name}");
            }
            verdict => assert!(
                !down && matches!(verdict, Some(Verdict::Pass { .. })),
                "{name}: {verdict:?}"
            ),
        }
    }
}

#[tokio::test]
async fn an_engine_that_does_not_answer_is_unverified_and_no_such_service_skipped() {
    let absent = found("absent", SHARING, Reporting::absent(), Asked::Awaited).await;
    assert!(matches!(absent, Some(Verdict::Unverified { .. })));
    let apart = found("apart", APART, client(Lifecycle::Running), Asked::Awaited).await;
    assert!(matches!(apart, Some(Verdict::Skipped { .. })));
}

#[tokio::test]
async fn a_guard_that_is_not_closed_from_its_first_moment_is_a_warning() {
    let engine = client(Lifecycle::Running);
    let verdict = found("alone", SHARING, engine, Asked::Closed).await;

    let Some(Verdict::Warn(problem)) = verdict else {
        unreachable!("nothing showed the engine takes it, and yet {verdict:?}");
    };
    assert_eq!(problem.code, GUARD_ALONE);
    assert!(problem.summary.contains("gluetun"), "{problem:?}");
}
