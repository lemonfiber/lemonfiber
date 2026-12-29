use std::sync::Arc;

use lemonfiber_fixtures::support::Reporting;

use super::{refusal, verdict, RootlessCheck, CHECK};
use crate::doctor::{Category, Check as _, Verdict};
use crate::error::codes::env::ENGINE_ROOTLESS;
use crate::ports::docker::{Failure, Target};

/// What the check finds of `engine`.
async fn found(engine: Reporting) -> Option<Verdict> {
    let check = RootlessCheck::new(Arc::new(engine), &Target::local());
    assert_eq!(check.category(), Category::Environment);
    assert_eq!(check.reports().map(|one| one.check).as_deref(), Some(CHECK));
    check.run().await.into_iter().next().map(|one| one.verdict)
}

#[tokio::test]
async fn a_rootless_engine_is_a_failure_naming_it_and_the_way_out() {
    let verdict = found(Reporting::default().saying_rootless(true)).await;

    let Some(Verdict::Fail(problem)) = verdict else {
        unreachable!("a rootless engine is a failure, not {verdict:?}");
    };
    assert_eq!(problem.code, ENGINE_ROOTLESS);
    assert!(problem.summary.contains("rootless Docker engine"));
    assert!(!problem.summary.contains("nothing was started"));
    assert!(problem
        .remedies
        .iter()
        .any(|remedy| remedy.action.contains("ordinary Docker engine")));
}

#[tokio::test]
async fn an_ordinary_engine_passes_and_one_that_does_not_say_is_no_reason_to_stop() {
    assert!(matches!(
        found(Reporting::default().saying_rootless(false)).await,
        Some(Verdict::Pass { .. })
    ));
    assert!(matches!(
        found(Reporting::default()).await,
        Some(Verdict::Skipped { .. })
    ));
    assert!(refusal(&Reporting::default()).await.is_none());
}

#[test]
fn an_engine_that_could_not_be_asked_is_said_with_why() {
    let said = verdict(
        Err(Failure::Unreachable {
            reason: "nothing listens there".to_owned(),
        }),
        None,
    );

    assert!(
        matches!(&said, Verdict::Skipped { reason }
            if reason.contains("could not be asked") && reason.contains("nothing listens there")),
        "{said:?}"
    );
}

#[test]
fn whose_configuration_chose_roots_engine_is_said_whatever_the_engine_answers() {
    let chosen = "the context desk of ana's configuration says so";
    let unreachable = Err(Failure::Unreachable {
        reason: "nothing listens there".to_owned(),
    });

    for said in [Ok(Some(true)), Ok(Some(false)), Ok(None), unreachable] {
        let told = match verdict(said, Some(chosen)) {
            Verdict::Fail(problem) => problem.detail,
            Verdict::Pass { note } => note,
            Verdict::Skipped { reason } => Some(reason),
            other => unreachable!("an engine is not answered with {other:?}"),
        };
        assert!(told.is_some_and(|told| told.contains(chosen)));
    }
}
