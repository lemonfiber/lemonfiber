//! Taking whole directories away while holding the stack, whose lock may lie in one of them.

use std::path::{Path, PathBuf};

use super::lock::{Claim, lockfile};
use crate::app::Ctx;
use crate::ports::filesystem::Fault;

/// Remove each of `trees`, for an operation that holds the stack, leaving each of
/// `kept`: the tree the stack's lock lies in after every other, and the lock after
/// everything beside it, so no other run finds the stack free while a part of what is going
/// still stands.
pub(crate) async fn erased(
    ctx: &Ctx,
    _claim: &Claim,
    mut trees: Vec<PathBuf>,
    kept: &[PathBuf],
) -> Vec<(PathBuf, Result<(), Fault>)> {
    let lock = lockfile(ctx).unwrap_or_default();
    trees.sort_by_key(|tree| lock.starts_with(tree));
    let mut came_to = Vec::new();
    for tree in trees {
        let gone = went(ctx, &tree, &lock, kept).await;
        came_to.push((tree, gone));
    }
    came_to
}

/// Remove `tree` but for `kept`, and `lock` last where it lies in it.
async fn went(ctx: &Ctx, tree: &Path, lock: &Path, kept: &[PathBuf]) -> Result<(), Fault> {
    let eraser = &ctx.seams.eraser;
    let kept: Vec<PathBuf> = kept
        .iter()
        .filter(|kept| kept.starts_with(tree))
        .cloned()
        .collect();
    let locked = lock.starts_with(tree);
    let mut leaving = kept.clone();
    leaving.extend(locked.then(|| lock.to_path_buf()));
    if !leaving.is_empty() {
        eraser.erase_leaving(tree, &leaving).await?;
    }
    if locked {
        eraser.erase(lock).await?;
    }
    if kept.is_empty() {
        eraser.erase(tree).await?;
    }
    Ok(())
}
