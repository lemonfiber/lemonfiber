use super::{UnendedCheck, CHECK};
use crate::doctor::{Check as _, Verdict};
use crate::test_support::a_context;

#[tokio::test]
async fn a_stack_nothing_was_left_running_of_passes() {
    let found = UnendedCheck::new(a_context().build()).run().await;
    assert!(
        matches!(found.as_slice(), [one] if one.check == CHECK
            && matches!(one.verdict, Verdict::Pass { .. })),
        "{found:?}"
    );
}
