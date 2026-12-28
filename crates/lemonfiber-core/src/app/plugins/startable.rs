//! Whether what a plugin brings may start on this machine now, asked before anything is
//! written or taken away.

use crate::app::{engine, Ctx};
use crate::error::Problem;
use crate::model::Waiting;
use crate::plugin::Installed;

/// Refuse to start the services of `would` but `waiting` where this machine would resolve
/// their mounts somewhere else, or where one mounts a data location that is not there.
///
/// # Errors
///
/// Why none is to be started.
pub(super) async fn first(
    ctx: &Ctx,
    would: &Installed,
    waiting: &[String],
) -> Result<(), Box<Problem>> {
    engine::verified(ctx).await?;
    grounded(ctx, would, waiting).await
}

/// Refuse to start the services of `would` but those `waiting` holds back where one mounts a
/// data location that is not there.
///
/// # Errors
///
/// Why none is to be started.
pub(super) async fn again(
    ctx: &Ctx,
    would: &Installed,
    waiting: &[Waiting],
) -> Result<(), Box<Problem>> {
    grounded(ctx, would, &super::proving::held_back(waiting, would)).await
}

async fn grounded(ctx: &Ctx, would: &Installed, waiting: &[String]) -> Result<(), Box<Problem>> {
    engine::grounded::over_a_plugin(ctx, would, |id| !waiting.contains(id)).await
}
