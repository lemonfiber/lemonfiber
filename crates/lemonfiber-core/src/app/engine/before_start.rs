//! What a start does before it writes the project: it installs what its forms offer to
//! install, is refused where the engine cannot hold a fence it needs, and keeps out of the
//! household's accounts whom the last restore left to be kept out; and what it would run into
//! and creates again.

use std::ops::ControlFlow;

use super::installing::Brought;
use super::{installing, keeps_running, readied, starts, unheld, Readied};
use crate::app::restore::household;
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::LifecycleReport;
use crate::stack::compose::Action;

/// What `action` installs before it starts, answering `offer` with each of `approved`, or the
/// report it ends with where nothing answers what it offers to install.
///
/// # Errors
///
/// Where the engine cannot hold a fence the start or an install needs, or an install was
/// answered for another offer or did not hold.
pub(super) async fn installed(
    ctx: &Ctx,
    claim: &super::Claim,
    forms: &[String],
    action: &Action,
    (offer, approved): (Option<&str>, &[String]),
) -> Result<ControlFlow<LifecycleReport, Brought>, Box<Problem>> {
    if ctx.dry_run || !starts(action) {
        return Ok(ControlFlow::Continue(Brought::default()));
    }
    let pending = match action {
        Action::Up => Box::pin(installing::pending(ctx, forms)).await,
        _ => None,
    };
    let mut installed = Brought::default();
    if let Some(offline) = pending {
        let Readied { report, .. } = Box::pin(readied(
            &ctx.clone().rehearsing(),
            claim,
            forms,
            action,
            false,
        ))
        .await?;
        if offer.is_some() {
            unheld::refused(ctx, forms, action, &offline.coming).await?;
        }
        match Box::pin(installing::answer(ctx, claim, offline, offer, approved)).await? {
            installing::Answered::Unanswered(offline) => {
                let mut unstarted = installing::unstarted(action.name(), report.plan, offline);
                unstarted.watched = crate::seed::run::unwatching(ctx, forms, &[]).await;
                return Ok(ControlFlow::Break(unstarted));
            }
            installing::Answered::Installed(brought) => installed = *brought,
        }
    }
    if installed.services.is_empty() {
        unheld::refused(ctx, forms, action, &[]).await?;
    }
    installed.household = Box::pin(household::settled(ctx, claim)).await;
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

/// Say in `report` what `action`, which starts or restarts `addressed` and stops
/// `leaving_behind`, would do besides: what it first starts, whom it keeps out after a restore,
/// and what the outside watcher loses to it.
pub(super) async fn rehearsed(
    ctx: &Ctx,
    forms: &[String],
    action: &Action,
    (addressed, leaving_behind): (&[String], &[String]),
    report: &mut LifecycleReport,
) {
    if starts(action) {
        report.after_restore = crate::app::restore::owing::rehearsed(ctx);
    }
    if action == &Action::Up {
        report.watched = crate::seed::run::unwatching(ctx, forms, leaving_behind).await;
    }
    if starts(action) || matches!(action, Action::Restart(_)) {
        report.first = super::first::rehearsed(ctx, addressed).await;
    }
}
