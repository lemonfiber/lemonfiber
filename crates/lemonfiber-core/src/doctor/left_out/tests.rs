use async_trait::async_trait;

use super::{LeftOutCheck, problem};
use crate::doctor::waiting::Holds;
use crate::doctor::{Category, Check, Verdict};
use crate::model::{LeftOut, Waiting, Wanted};

/// Nothing waits for the operator.
struct Nobody;

#[async_trait]
impl Holds for Nobody {
    async fn waiting(&self) -> Result<Vec<Waiting>, ()> {
        Ok(Vec::new())
    }
}

#[tokio::test]
async fn a_machine_that_left_nothing_out_passes() {
    let ctx = crate::test_support::a_context().build();
    let check = LeftOutCheck::new(ctx, std::sync::Arc::new(Nobody));
    assert_eq!(check.category(), Category::Services);

    let found = check.run().await;

    assert!(
        found
            .iter()
            .all(|one| matches!(one.verdict, Verdict::Pass { .. }))
    );
}

#[test]
fn a_service_that_runs_on_without_its_change_is_named_with_why() {
    let said = problem(&[LeftOut {
        service: "books".to_owned(),
        runs_on: true,
        wants: Wanted::Files {
            why: "the disk is full".to_owned(),
            remedy: "Free 1 GiB".to_owned(),
        },
    }]);

    assert!(said.summary.contains("books"), "{}", said.summary);
    let detail = said.detail.unwrap_or_default();
    assert!(detail.contains("what changed for it is not in"), "{detail}");
    assert!(detail.contains("the disk is full. Free 1 GiB"), "{detail}");
}
