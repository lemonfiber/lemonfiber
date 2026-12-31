//! Applying a confirmed plan: drawn again first and applied only where it still stands, each
//! file journalled before its curator is asked to delete it, and each answered removed, kept
//! or already gone.

use super::super::playback;
use crate::app::Ctx;
use crate::error::Problem;
use crate::journal::{Change, Kind};
use crate::model::{
    Cleaned, CleanedFile, CleanupApplied, CleanupCandidate, CleanupPlan, CleanupTitle,
};
use crate::ports::service::{CuratorId, DeletedFile, Deletion};
use crate::wiring::Fillers;

/// The operation the journal names a cleanup by.
const OPERATION: &str = "cleanup";

/// Why a file was kept where its curator could not be asked.
const UNASKED: &str = "its curator could not be asked";

/// Why a file was kept where it could not be journalled first.
const UNJOURNALLED: &str = "it could not be journalled first, so it was not deleted";

/// Why a file was kept where its curator did not answer of it.
const UNANSWERED: &str = "its curator did not say what became of it";

/// Apply the plan drawn as `id`, where it still stands, keeping what the apply came to;
/// on a rehearsal, answer the plan it would apply and remove nothing.
///
/// # Errors
///
/// Where cleanup is held, `id` is not a plan waiting, what the household watched and asked
/// cannot be read, the plan has changed, or what cleanup keeps cannot be read or written.
pub(super) async fn applied(
    ctx: &Ctx,
    fillers: &Fillers,
    id: &str,
) -> Result<Option<CleanupPlan>, Box<Problem>> {
    if crate::settings::cleanup_held(ctx) {
        return Err(super::held());
    }
    if !super::store::kept(ctx)?.may_apply(id) {
        return Err(super::no_such_plan(id));
    }
    let drawn = super::drawn(ctx, fillers).await;
    let deletions = drawn.as_ref().map_or(0, |drawn| drawn.deletions);
    let held = playback::holding(ctx)?;
    let mut kept = super::store::kept(ctx)?;
    if !kept.may_apply(id) {
        return Err(super::no_such_plan(id));
    }
    let now = match drawn.and_then(|drawn| drawn.standing(ctx)) {
        Ok(now) => now,
        Err(gap) => {
            kept.refused = Some(gap.why.clone());
            super::store::keep(ctx, &kept)?;
            return Err(super::super::refused(
                crate::error::codes::cleanup::NO_WATCH_DATA,
                super::AUTOMATION,
                gap.why,
            ));
        }
    };
    let Some(plan) = now.as_ref().filter(|plan| plan.id == id).cloned() else {
        let refusal = super::changed(id, now.as_ref());
        kept.drew(now);
        super::store::keep(ctx, &kept)?;
        return Err(refusal);
    };
    if ctx.dry_run {
        return Ok(Some(plan));
    }
    kept.spend(id);
    kept.applying = true;
    super::store::keep(ctx, &kept)?;
    drop(held);
    let mut files = removed(ctx, fillers, &plan, deletions).await;
    let _held = playback::holding(ctx)?;
    if playback::deletions(ctx) != Some(deletions) {
        files.clear();
    }
    let mut kept = super::store::kept(ctx)?;
    kept.applying = false;
    kept.nothing_matches = false;
    kept.applied = Some(CleanupApplied {
        plan: plan.id,
        at: ctx.stamp(),
        files,
    });
    super::store::keep(ctx, &kept)?;
    Ok(None)
}

/// Each file of `plan`, drawn while the history had been deleted `deletions` times, asked of
/// its curator, title by title, and what that came to.
async fn removed(
    ctx: &Ctx,
    fillers: &Fillers,
    plan: &CleanupPlan,
    deletions: u64,
) -> Vec<CleanedFile> {
    let mut files = Vec::new();
    for title in &plan.titles {
        files.extend(removed_of(ctx, fillers, (plan, deletions), title).await);
    }
    files
}

/// Each candidate of `title` journalled, then asked of its curator, and what that came to.
async fn removed_of(
    ctx: &Ctx,
    fillers: &Fillers,
    drawn: (&CleanupPlan, u64),
    title: &CleanupTitle,
) -> Vec<CleanedFile> {
    let Some(curator) = super::curator(ctx, fillers, &title.curator).await else {
        return kept_all(title, UNASKED);
    };
    if journalled(ctx, drawn, title).is_err() {
        return kept_all(title, UNJOURNALLED);
    }
    let ids: Vec<CuratorId> = title
        .candidates
        .iter()
        .map(|candidate| candidate.file.id.clone())
        .collect();
    match curator.delete_files(title.kind, &title.id, &ids).await {
        Ok(deleted) => title
            .candidates
            .iter()
            .map(|candidate| answered(title, candidate, &deleted))
            .collect(),
        Err(failure) => kept_all(title, &failure.to_string()),
    }
}

/// Journal each candidate of `title`, applied from `plan`, before any is deleted: without its
/// evidence where the history it was drawn from had been deleted fewer times than by now.
pub(super) fn journalled(
    ctx: &Ctx,
    (plan, deletions): (&CleanupPlan, u64),
    title: &CleanupTitle,
) -> Result<(), crate::config::store::Failure> {
    let _held = playback::holding(ctx);
    let forgotten = playback::deletions(ctx) != Some(deletions);
    let changes: Vec<Change> = title
        .candidates
        .iter()
        .map(|candidate| Change {
            at: ctx.stamp(),
            operation: OPERATION.to_owned(),
            target: title.curator.clone(),
            kind: Kind::Cleaned {
                kind: title.kind,
                title: title.id.clone(),
                name: title.title.clone(),
                episodes: candidate.episodes.clone(),
                path: candidate.file.path.clone(),
                plan: plan.id.clone(),
                rule: candidate.rule,
                evidence: (!forgotten).then_some(candidate.evidence),
            },
        })
        .collect();
    crate::app::targets::layout(ctx).map_or(Err(crate::config::store::Failure::Nowhere), |paths| {
        crate::app::recover::journalled(&paths.journal(), &changes)
    })
}

/// What asking to delete `candidate` of `title` came to, from the curator's `deleted`.
fn answered(
    title: &CleanupTitle,
    candidate: &CleanupCandidate,
    deleted: &[DeletedFile],
) -> CleanedFile {
    let came_to = deleted
        .iter()
        .find(|file| file.id == candidate.file.id)
        .map(|file| match file.came_to {
            Deletion::Deleted => Cleaned::Removed,
            Deletion::AlreadyGone => Cleaned::AlreadyGone,
        });
    CleanedFile {
        curator: title.curator.clone(),
        title: title.title.clone(),
        path: candidate.file.path.clone(),
        came_to: came_to.unwrap_or(Cleaned::Kept),
        why: came_to.is_none().then(|| UNANSWERED.to_owned()),
    }
}

/// Every candidate of `title` kept, saying `why`.
fn kept_all(title: &CleanupTitle, why: &str) -> Vec<CleanedFile> {
    title
        .candidates
        .iter()
        .map(|candidate| CleanedFile {
            curator: title.curator.clone(),
            title: title.title.clone(),
            path: candidate.file.path.clone(),
            came_to: Cleaned::Kept,
            why: Some(why.to_owned()),
        })
        .collect()
}
