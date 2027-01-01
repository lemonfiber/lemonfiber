use std::sync::Arc;

use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::Reporting;

use super::{CHECK, LeftBehindCheck};
use crate::doctor::{Category, Check, Verdict};
use crate::error::codes::stack::LEFT_BEHIND;
use crate::ports::docker::{Health, Lifecycle};

/// The fence image the check is handed.
const IMAGE: &str = "ghcr.io/lemonfiber/fence:0.19.0";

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

/// Both containers running, the client in the guard's network as the engine says.
fn up() -> Reporting {
    Reporting::holding(&["guard", "client"], Lifecycle::Running, Health::Healthy)
        .within("client", "id-guard")
}

/// What the check finds over `engine`, whose networks hold `addresses`, in `project`.
async fn found(
    name: &str,
    project: &str,
    engine: Reporting,
    addresses: &[(&str, &str)],
) -> Option<Verdict> {
    let dir = Scratch::new(&format!("left-behind-{name}"));
    let _ = std::fs::write(dir.join(crate::project::FILE), project);
    let mut ctx = crate::test_support::a_context()
        .engine(Arc::new(engine))
        .stack_in(dir)
        .build();
    ctx.seams.program = Proving::addressed(addresses);
    let check = LeftBehindCheck::new(ctx, Some(IMAGE));
    assert_eq!(check.category(), Category::Services);
    assert_eq!(check.reports().map(|one| one.check), Some(CHECK.to_owned()));
    let mut findings = check.run().await;
    assert_eq!(findings.len(), 1);
    findings.pop().map(|one| one.verdict)
}

#[tokio::test]
async fn a_service_left_in_a_network_that_is_gone_fails_by_name_with_the_command() {
    let addresses = [("id-guard", "172.18.0.3\n"), ("id-client", "127.0.0.1\n")];

    let verdict = found("gone", SHARING, up(), &addresses).await;

    let Some(Verdict::Fail(problem)) = verdict else {
        unreachable!("one left behind is a failure, not {verdict:?}");
    };
    assert_eq!(problem.code, LEFT_BEHIND);
    assert!(
        problem.summary.ends_with(": client in guard's"),
        "{problem:?}"
    );
    assert!(
        problem
            .remedies
            .iter()
            .any(|remedy| remedy.action.contains("lemonfiber up"))
    );
}

#[tokio::test]
async fn a_service_in_the_network_the_other_has_now_passes() {
    let addresses = [("id-guard", "172.18.0.3\n"), ("id-client", "172.18.0.3\n")];

    let verdict = found("held", SHARING, up(), &addresses).await;

    assert!(matches!(verdict, Some(Verdict::Pass { .. })), "{verdict:?}");
}

#[tokio::test]
async fn a_network_or_an_engine_that_is_not_read_is_unverified() {
    for (name, engine) in [("unread", up()), ("absent", Reporting::absent())] {
        let verdict = found(name, SHARING, engine, &[]).await;

        assert!(
            matches!(verdict, Some(Verdict::Unverified { .. })),
            "{name}: {verdict:?}"
        );
    }
}

#[tokio::test]
async fn a_stack_sharing_no_network_is_skipped() {
    let verdict = found("apart", APART, up(), &[]).await;

    assert!(
        matches!(verdict, Some(Verdict::Skipped { .. })),
        "{verdict:?}"
    );
}
