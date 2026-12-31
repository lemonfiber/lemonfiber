//! What a start does before it writes the project: it installs what its forms offer to
//! install, and is refused where the engine cannot hold a fence it needs; and what it would
//! run into and creates again.

use std::ops::ControlFlow;

use super::installing::Brought;
use super::{
    halted, installing, keeps_running, readied, rooted, starts, unheld, verified, Readied,
};
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::LifecycleReport;
use crate::stack::compose::Action;

/// What every action does just before it runs: a start or a restart refused on a rootless
/// engine and where a directory the project mounts is reached through a link, then what the action brings
/// back or takes away let go of.
///
/// # Errors
///
/// The refusal of a start or a restart on a rootless engine, or over a directory reached
/// through a link.
pub(crate) async fn before(
    ctx: &Ctx,
    action: &Action,
    addressed: &[String],
) -> Result<(), Box<Problem>> {
    if runs_containers(action) {
        rooted(ctx).await?;
        crate::app::project::unlinked(ctx, addressed)?;
    }
    halted::before(ctx, action, addressed);
    Ok(())
}

/// Whether `action` runs a container, new or again.
const fn runs_containers(action: &Action) -> bool {
    matches!(
        action,
        Action::Up | Action::Start(_) | Action::Restart(_) | Action::Once(_)
    )
}

/// Whether containers may be started here: the machine has what the stack mounts, and its
/// engine is one a stack is started on.
///
/// # Errors
///
/// Returns the [`Problem`] of [`verified`] or of [`rooted`], whichever refused first.
pub(crate) async fn startable(ctx: &Ctx) -> Result<(), Box<Problem>> {
    verified(ctx).await?;
    rooted(ctx).await
}

/// What `action` installs before it starts, answering `offer` with each of `approved`, or the
/// report it ends with where nothing answers what it offers to install.
///
/// # Errors
///
/// Where the engine is a rootless one or cannot hold a fence the start or an install needs,
/// or an install was answered for another offer or did not hold.
pub(super) async fn installed(
    ctx: &Ctx,
    forms: &[String],
    action: &Action,
    (offer, approved): (Option<&str>, &[String]),
) -> Result<ControlFlow<LifecycleReport, Brought>, Box<Problem>> {
    if ctx.dry_run || !keeps_running(action) {
        return Ok(ControlFlow::Continue(Brought::default()));
    }
    rooted(ctx).await?;
    if !starts(action) {
        return Ok(ControlFlow::Continue(Brought::default()));
    }
    let pending = match action {
        Action::Up => Box::pin(installing::pending(ctx, forms)).await,
        _ => None,
    };
    let mut installed = Brought::default();
    if let Some(offline) = pending {
        let Readied { report, .. } =
            Box::pin(readied(&ctx.clone().rehearsing(), forms, action, false)).await?;
        if offer.is_some() {
            unheld::refused(ctx, forms, action, &offline.coming).await?;
        }
        match Box::pin(installing::answer(ctx, offline, offer, approved)).await? {
            installing::Answered::Unanswered(offline) => {
                let mut unstarted = installing::unstarted(action.name(), report.plan, offline);
                unstarted.watched = crate::seed::run::unwatching(ctx, forms, &[]).await;
                return Ok(ControlFlow::Break(unstarted));
            }
            installing::Answered::Installed(brought) => installed = brought,
        }
    }
    if installed.services.is_empty() {
        unheld::refused(ctx, forms, action, &[]).await?;
    }
    Ok(ControlFlow::Continue(installed))
}

/// What a start would run into and does before it runs: each host port it wants that something
/// else holds, the networks it takes away, and the volumes it copies. Nothing for any other
/// action, which binds nothing; a rehearsal is told as a real start is.
pub(super) async fn binding(
    ctx: &Ctx,
    action: &Action,
    (manifest, topology): (&lemonfiber_manifest::Manifest, &crate::topology::Topology),
    addressed: &[String],
) -> (
    Vec<crate::model::ConflictReport>,
    crate::app::project::Sweep,
    crate::app::project::Copies,
) {
    if !starts(action) {
        return (
            Vec::new(),
            crate::app::project::Sweep::default(),
            crate::app::project::Copies::default(),
        );
    }
    (
        crate::app::preflight::conflicting_ports(ctx, manifest, addressed).await,
        crate::app::project::swept(ctx, topology).await,
        crate::app::project::copies(ctx, manifest).await,
    )
}

/// Each of `addressed` that is stopped and whose container `action` creates again before it
/// starts it, with the networks `going` taken away, and each service inside its network.
pub(super) async fn created_again(
    ctx: &Ctx,
    action: &Action,
    addressed: &[String],
    going: &[String],
) -> Vec<crate::model::CreatedAgain> {
    if keeps_running(action) {
        crate::app::project::loose(ctx, addressed, going).await
    } else {
        Vec::new()
    }
}
