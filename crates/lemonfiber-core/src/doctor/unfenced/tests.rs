use std::sync::Arc;

use lemonfiber_fixtures::support::Reporting;

use super::{UnfencedCheck, CHECK};
use crate::doctor::{Category, Check, Verdict};
use crate::error::codes::stack::OUTSIDE_FENCE;
use crate::ports::docker::{Health, Lifecycle};

/// What the check finds of `fenced` over `engine`.
async fn found(engine: Reporting, fenced: &[&str]) -> Option<Verdict> {
    let fenced = fenced.iter().map(|one| (*one).to_owned()).collect();
    let check = UnfencedCheck::new(Arc::new(engine), "lemonfiber".to_owned(), fenced);
    assert_eq!(check.category(), Category::Services);
    assert_eq!(check.reports().map(|one| one.check), Some(CHECK.to_owned()));
    let mut findings = check.run().await;
    assert_eq!(findings.len(), 1);
    findings.pop().map(|one| one.verdict)
}

fn up(services: &[&str]) -> Reporting {
    Reporting::holding(services, Lifecycle::Running, Health::Healthy)
}

#[tokio::test]
async fn a_service_outside_its_fence_fails_by_name_and_says_what_puts_it_behind_it() {
    let verdict = found(up(&["solver", "door", "door-fence"]), &["solver", "door"]).await;

    let Some(Verdict::Fail(problem)) = verdict else {
        unreachable!("a service outside its fence is a failure, not {verdict:?}");
    };
    assert_eq!(problem.code, OUTSIDE_FENCE);
    assert!(problem.summary.ends_with(": solver"), "{problem:?}");
    assert!(
        problem
            .remedies
            .iter()
            .any(|remedy| remedy.action.contains("lemonfiber up")),
        "{problem:?}"
    );
}

#[tokio::test]
async fn every_service_behind_its_fence_passes_and_none_fenced_is_skipped() {
    let behind = found(up(&["door", "door-fence"]), &["door"]).await;
    let none = found(up(&["door"]), &[]).await;

    assert!(matches!(behind, Some(Verdict::Pass { .. })), "{behind:?}");
    assert!(matches!(none, Some(Verdict::Skipped { .. })), "{none:?}");
}

#[tokio::test]
async fn an_engine_that_does_not_answer_leaves_it_unverified_never_passed() {
    let silent = Reporting {
        reachable: false,
        ..up(&["door"])
    };

    let verdict = found(silent, &["door"]).await;

    assert!(
        matches!(verdict, Some(Verdict::Unverified { .. })),
        "{verdict:?}"
    );
}
