//! A start at boot on a machine where nothing was ever started.

use super::*;

#[tokio::test]
async fn a_machine_that_never_started_anything_starts_nothing_and_raises_nothing() {
    let ctx = ctx_at("never-started", plugged_in(1_000), awake());
    asked(&ctx, &Returning::default().answering(true));

    let ran = run(&ctx).await;
    assert!(ran.as_ref().is_ok_and(LifecycleReport::declined));
    let said = held(&ran);

    assert!(
        said.as_ref()
            .is_some_and(|said| said.contains("nothing was ever started")),
        "{said:?}"
    );
    assert!(!tried_it(&ctx));
}
