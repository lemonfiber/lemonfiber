use std::sync::Arc;

use lemonfiber_fixtures::proving::Proving;

use super::{CHECK, FenceCheck};
use crate::doctor::{Check, Verdict};
use crate::error::codes::stack::FENCE_UNHELD;

const IMAGE: &str = "ghcr.io/lemonfiber/fence:0.19.0";

/// What the check finds of `fenced`, over an engine running `image` as `program` does.
async fn found(
    program: &Arc<Proving>,
    image: Option<&'static str>,
    fenced: &[&str],
) -> Option<Verdict> {
    let fenced = fenced.iter().map(|one| (*one).to_owned()).collect();
    let check = FenceCheck::new(program.clone(), image, fenced);
    let mut findings = check.run().await;
    assert_eq!(findings.len(), 1);
    assert_eq!(check.reports().map(|one| one.check), Some(CHECK.to_owned()));
    findings
        .pop()
        .filter(|one| one.check == CHECK)
        .map(|one| one.verdict)
}

#[tokio::test]
async fn an_engine_holding_the_rules_passes_naming_each_service_and_fetches_no_image() {
    let program = Proving::fencing();

    let verdict = found(&program, Some(IMAGE), &["solver", "door"]).await;

    assert!(
        matches!(&verdict, Some(Verdict::Pass { note: Some(note) }) if note.ends_with(": door, solver")),
        "{verdict:?}"
    );
    assert_eq!(
        program
            .asked()
            .iter()
            .map(|run| run.pull)
            .collect::<Vec<_>>(),
        [false]
    );
}

#[tokio::test]
async fn an_engine_that_cannot_hold_the_rules_fails_naming_each_service_and_why() {
    let program = Proving::exiting(1, "nft: Operation not permitted");

    let verdict = found(&program, Some(IMAGE), &["door"]).await;

    let Some(Verdict::Fail(problem)) = verdict else {
        unreachable!("an engine that cannot hold the rules is a failure, not {verdict:?}");
    };
    assert_eq!(problem.code, FENCE_UNHELD);
    assert!(problem.summary.contains("door"), "{problem:?}");
    assert!(!problem.remedies.is_empty());
    assert!(
        problem
            .detail
            .is_some_and(|why| why.contains("Operation not permitted"))
    );
}

#[tokio::test]
async fn an_engine_that_was_not_asked_is_unverified_saying_why() {
    for (program, image, why) in [
        (Proving::unreachable(), Some(IMAGE), "no engine in a test"),
        (Proving::exiting(125, ""), Some(IMAGE), "exited 125"),
        (Proving::fencing(), None, "pins no fence image"),
    ] {
        let verdict = found(&program, image, &["door"]).await;
        assert!(
            matches!(&verdict, Some(Verdict::Unverified { reason, .. }) if reason.contains(why)),
            "{verdict:?}"
        );
    }
}

#[tokio::test]
async fn a_stack_running_nothing_behind_a_fence_is_skipped_and_asks_nothing() {
    let program = Proving::fencing();

    let verdict = found(&program, Some(IMAGE), &[]).await;

    assert!(
        matches!(verdict, Some(Verdict::Skipped { .. })),
        "{verdict:?}"
    );
    assert!(program.asked().is_empty());
}
