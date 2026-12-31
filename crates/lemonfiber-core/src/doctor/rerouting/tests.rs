use super::{Changed, ReroutingCheck};
use crate::doctor::{Check as _, Verdict};
use crate::error::codes::bind::STILL_OPEN;

async fn found(changed: Option<bool>) -> Vec<Verdict> {
    let changed = changed.map(|open| Changed {
        said: "the file was changed; move it aside".to_owned(),
        open,
    });
    let found = ReroutingCheck::new(changed).run().await;
    found.into_iter().map(|one| one.verdict).collect()
}

#[tokio::test]
async fn an_address_that_may_be_open_warns_and_a_changed_file_alone_is_not_known() {
    let open = found(Some(true)).await;
    assert!(
        matches!(open.as_slice(), [Verdict::Warn(problem)] if problem.code == STILL_OPEN
            && problem.meaning.contains("move it aside")),
        "{open:?}"
    );
    let changed = found(Some(false)).await;
    assert!(
        matches!(changed.as_slice(), [Verdict::Unverified { reason, remedy }]
            if reason.contains("move it aside")
                && remedy.detail.as_deref() == Some("lemonfiber seed")),
        "{changed:?}"
    );
    assert!(matches!(
        found(None).await.as_slice(),
        [Verdict::Pass { .. }]
    ));
}
