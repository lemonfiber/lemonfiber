//! Taking whole directories away while holding the stack, whose lock may lie in one of them.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::lock::{lockfile, Claim};
use crate::app::Ctx;
use crate::ports::filesystem::Fault;

/// Remove each of `trees`, for an operation that holds the stack, leaving `kept` where one
/// is named: the tree the stack's lock lies in after every other, and the lock after
/// everything beside it, so no other run finds the stack free while a part of what is going
/// still stands. Where the operation is ended meanwhile, the part being removed is removed to
/// its end and the stack given back after that.
pub(crate) async fn erased(
    ctx: &Ctx,
    claim: &Claim,
    mut trees: Vec<PathBuf>,
    kept: Option<&Path>,
) -> Vec<(PathBuf, Result<(), Fault>)> {
    let lock = lockfile(ctx).unwrap_or_default();
    trees.sort_by_key(|tree| lock.starts_with(tree));
    let mut came_to = Vec::new();
    for tree in trees {
        let gone = went(ctx, claim, (&tree, &lock), kept).await;
        came_to.push((tree, gone));
    }
    came_to
}

/// Remove `tree` but for `kept`, and `lock` last where it lies in it.
async fn went(
    ctx: &Ctx,
    claim: &Claim,
    (tree, lock): (&Path, &Path),
    kept: Option<&Path>,
) -> Result<(), Fault> {
    let kept = kept.filter(|kept| kept.starts_with(tree));
    let locked = lock.starts_with(tree);
    let leaving: Vec<PathBuf> = kept
        .into_iter()
        .chain(locked.then_some(lock))
        .map(Path::to_path_buf)
        .collect();
    if !leaving.is_empty() {
        removed(ctx, claim, tree, leaving).await?;
    }
    if locked {
        removed(ctx, claim, lock, Vec::new()).await?;
    }
    if kept.is_none() {
        removed(ctx, claim, tree, Vec::new()).await?;
    }
    Ok(())
}

/// What is said of a removal that did not come to its end.
const BROKEN_OFF: &str = "the removal was broken off";

/// Remove `path`, or everything beneath it but `leaving` where that names something, on a task
/// that goes on to its end with a share of `claim`.
async fn removed(
    ctx: &Ctx,
    claim: &Claim,
    path: &Path,
    leaving: Vec<PathBuf>,
) -> Result<(), Fault> {
    let (eraser, share) = (Arc::clone(&ctx.seams.eraser), claim.share());
    let path = path.to_path_buf();
    let removing = tokio::spawn(async move {
        let removed = if leaving.is_empty() {
            eraser.erase(&path).await
        } else {
            eraser.erase_leaving(&path, &leaving).await
        };
        drop(share);
        removed
    });
    let broken_off = Err(Fault::new(BROKEN_OFF));
    removing.await.unwrap_or(broken_off)
}
