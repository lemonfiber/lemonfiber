//! Taking whole directories away while holding the stack, whose lock may lie in one of them.

use std::path::PathBuf;

use super::lock::{lockfile, Claim};
use crate::app::Ctx;
use crate::ports::filesystem::Fault;

/// Remove each of `trees`, for an operation that holds the stack: the one its lock lies in
/// after every other, and the lock after everything beside it, so no other run finds the
/// stack free while a part of what is going still stands.
pub(crate) async fn erased(
    ctx: &Ctx,
    _claim: &Claim,
    mut trees: Vec<PathBuf>,
) -> Vec<(PathBuf, Result<(), Fault>)> {
    let lock = lockfile(ctx).unwrap_or_default();
    trees.sort_by_key(|tree| lock.starts_with(tree));
    let mut came_to = Vec::new();
    for tree in trees {
        let gone = if lock.starts_with(&tree) {
            ctx.seams.eraser.erase_ending_with(&tree, &lock).await
        } else {
            ctx.seams.eraser.erase(&tree).await
        };
        came_to.push((tree, gone));
    }
    came_to
}
