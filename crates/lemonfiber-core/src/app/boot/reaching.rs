//! Waiting for the container engine, which on a desktop starts only after the login does.

use std::time::Duration;

use super::{AGAIN, LOOKS};
use crate::app::Ctx;

/// Wait until the container engine answers, or give up.
///
/// Asked through the ordinary listing rather than through a probe of its own: what
/// this needs to know is whether the thing every later step talks to is talking, and
/// a second way of asking would be a second answer to disagree with.
pub(in crate::app) async fn engine_in_time(ctx: &Ctx) -> bool {
    reachable(ctx, LOOKS, AGAIN).await
}

/// [`engine_in_time`], with its waiting spelled out.
pub(super) async fn reachable(ctx: &Ctx, looks: u32, again: Duration) -> bool {
    if ctx.seams.engine.list(&ctx.settings.project).await.is_ok() {
        return true;
    }
    ctx.narrator
        .say("waiting for the container engine to start")
        .await;
    for _ in 0..looks {
        tokio::time::sleep(again).await;
        if ctx.seams.engine.list(&ctx.settings.project).await.is_ok() {
            return true;
        }
    }
    false
}
