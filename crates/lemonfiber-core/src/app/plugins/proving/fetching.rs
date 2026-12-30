//! The images of what is not started yet, fetched all the same.

use std::path::Path;

use super::{invocation, pulled, Action, Addressed, Installed};
use crate::app::Ctx;

/// Fetch the image of each of `services` of `installed`, as far as this machine may and can.
pub(in crate::app::plugins) async fn fetched(
    ctx: &Ctx,
    installed: &Installed,
    stack: &Path,
    services: Vec<String>,
) {
    let action = Action::Pull(services);
    if crate::app::engine::fetching_refused(ctx, &action) {
        return;
    }
    let command = invocation(ctx, &Addressed::of(ctx, installed), stack, &action);
    let _ = pulled(ctx, &command).await;
}
