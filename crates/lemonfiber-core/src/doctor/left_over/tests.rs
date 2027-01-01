use std::sync::Arc;

use lemonfiber_fixtures::support::Reporting;

use super::{CHECK, LeftOverCheck};
use crate::doctor::{Category, Check, Verdict};
use crate::error::codes::stack::LEFT_OVER;
use crate::ports::docker::{Health, Lifecycle};
use crate::topology::{Placed, Topology};

/// What the check finds over `engine`, in a project placing `seerr` alone.
async fn found(engine: Reporting) -> Option<Verdict> {
    let mut ctx = crate::test_support::a_context().build();
    ctx.seams.engine = Arc::new(engine);
    let topology = Topology {
        placed: std::collections::BTreeMap::from([("seerr".to_owned(), Placed::Nowhere)]),
        ..Topology::default()
    };
    let check = LeftOverCheck::new(ctx, topology);
    assert_eq!(check.category(), Category::Services);
    assert_eq!(check.reports().map(|one| one.check), Some(CHECK.to_owned()));
    let mut findings = check.run().await;
    assert_eq!(findings.len(), 1);
    findings.pop().map(|one| one.verdict)
}

/// An engine holding `services`.
fn holding(services: &[&str]) -> Reporting {
    Reporting::holding(services, Lifecycle::Running, Health::Healthy)
}

#[tokio::test]
async fn a_container_of_a_service_nothing_declares_is_warned_of_with_what_removes_it() {
    let verdict = found(holding(&["seerr", "readarr"])).await;

    let Some(Verdict::Warn(problem)) = verdict else {
        unreachable!("one left over is a warning, not {verdict:?}");
    };
    assert_eq!(problem.code, LEFT_OVER);
    assert!(problem.summary.ends_with(": readarr"), "{problem:?}");
    assert!(
        problem
            .remedies
            .iter()
            .any(|remedy| remedy.detail.as_deref() == Some("docker rm --force id-readarr")),
        "{problem:?}"
    );
}

#[tokio::test]
async fn a_machine_with_nothing_left_over_passes() {
    let verdict = found(holding(&["seerr"])).await;

    assert!(matches!(verdict, Some(Verdict::Pass { .. })), "{verdict:?}");
}

#[tokio::test]
async fn an_engine_that_does_not_answer_leaves_it_unverified() {
    let verdict = found(Reporting::absent()).await;

    assert!(
        matches!(verdict, Some(Verdict::Unverified { .. })),
        "{verdict:?}"
    );
}
