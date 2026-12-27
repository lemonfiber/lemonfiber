//! The services an update had to start that did not run before it, to prove the release or the
//! copy each moved to: stopped again once it is done, so an update starts nothing for a
//! household that was not running it.

use std::collections::BTreeSet;

use lemonfiber_manifest::Manifest;

use super::staging::whole;
use crate::app::{engine, Ctx};
use crate::stack::compose::Action;

/// Each service running now; nothing where the engine cannot say.
pub(super) async fn running(ctx: &Ctx) -> Option<BTreeSet<String>> {
    let held = engine::Containers::read(ctx).await;
    (!held.unread()).then(|| held.living())
}

/// Stop each service running now that belongs with none of `before`, those running before
/// the update; which of them stopped, and none where the engine could not say what ran.
pub(super) async fn stopped_again(
    ctx: &Ctx,
    manifest: &Manifest,
    before: Option<BTreeSet<String>>,
) -> Vec<String> {
    let Some((before, now)) = before.zip(running(ctx).await) else {
        return Vec::new();
    };
    let kept = engine::belonging(ctx, manifest, &before);
    let idle: Vec<String> = now.difference(&kept).cloned().collect();
    if idle.is_empty() || whole(ctx, &Action::Stop(idle.clone())).await.is_err() {
        return Vec::new();
    }
    let left = running(ctx).await.unwrap_or_default();
    idle.into_iter()
        .filter(|service| !left.contains(service))
        .collect()
}
