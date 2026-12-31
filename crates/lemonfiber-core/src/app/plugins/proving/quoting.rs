//! What a service a proof asked wrote, where asking it established nothing.

use crate::app::Ctx;
use crate::plugin::Verdict;

/// The last lines `service` wrote, where asking it `came_to` nothing that could be judged;
/// none otherwise.
pub(in crate::app::plugins) async fn said(
    ctx: &Ctx,
    service: &str,
    came_to: &Verdict,
) -> Vec<String> {
    if !matches!(came_to, Verdict::Unproven { .. }) {
        return Vec::new();
    }
    crate::app::engine::lately(ctx, &[service.to_owned()])
        .await
        .into_iter()
        .map(|line| line.line)
        .collect()
}
