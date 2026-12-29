use std::sync::Arc;

use super::{SinceRestoreCheck, CHECK};
use crate::app::fixtures::{keeping_apart, FakeArchive};
use crate::app::Ctx;
use crate::doctor::{Check as _, Verdict};

/// A run whose record of what was restored holds `text`, where any is there.
fn machine(text: Option<&str>) -> Ctx {
    let ctx = crate::test_support::a_context().build();
    let ctx = keeping_apart(ctx, &Arc::new(FakeArchive::roomy()));
    let at = ctx.archives.as_ref().map(|kept| kept.paths.awaited());
    let at = at.unwrap_or_default();
    let _ = at.parent().map(std::fs::create_dir_all);
    if let Some(text) = text {
        assert!(std::fs::write(&at, text).is_ok());
    }
    ctx
}

/// What the check says of `ctx`.
async fn verdict(ctx: Ctx) -> Option<Verdict> {
    let check = SinceRestoreCheck::new(ctx);
    assert!(check.reports().is_some_and(|one| one.check == CHECK));
    check.run().await.pop().map(|finding| finding.verdict)
}

#[tokio::test]
async fn what_has_not_been_healthy_since_a_restore_is_named() {
    let nothing = verdict(machine(None)).await;
    assert!(matches!(nothing, Some(Verdict::Pass { .. })));

    let waiting = r#"[{"at":"2026-01-01T10:00:00Z","landed":true,"is_whole":false,"services":{"sonarr":{"ran":true}}}]"#;
    let said = match verdict(machine(Some(waiting))).await {
        Some(Verdict::Warn(problem)) => problem.detail.unwrap_or_default(),
        other => unreachable!("it is waited for: {other:?}"),
    };
    assert!(said.contains("sonarr"), "{said}");
    assert!(said.contains("nothing leads back"), "{said}");

    let unread = verdict(machine(Some("{"))).await;
    assert!(matches!(unread, Some(Verdict::Unverified { .. })));
}
