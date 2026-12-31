//! What a start does before it writes the project: it installs what its forms offer to
//! install, and is refused where the engine cannot hold a fence it needs; and what it would
//! run into and creates again.

use std::ops::ControlFlow;

use super::installing::Brought;
use super::{installing, keeps_running, readied, starts, unheld, Readied};
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::LifecycleReport;
use crate::settings::run::Awaited;
use crate::stack::compose::Action;

/// Each install that was cut off stopped, then what `action` installs before it starts,
/// answering `offer` with each of `approved`, or the report it ends with where nothing answers
/// what it offers to install.
///
/// # Errors
///
/// Where an install that was cut off could not be told or stopped, the engine cannot hold a
/// fence the start or an install needs, or an install was answered for another offer or did not
/// hold.
pub(super) async fn installed(
    ctx: &Ctx,
    forms: &[String],
    action: &Action,
    (offer, approved): (Option<&str>, &[String]),
) -> Result<ControlFlow<LifecycleReport, Brought>, Box<Problem>> {
    if starts(action) || matches!(action, Action::Restart(_)) {
        crate::app::plugins::cut_off::stopped(ctx).await?;
    }
    if ctx.dry_run || !starts(action) {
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
    coded(ctx, forms, action, &mut installed).await;
    Ok(ControlFlow::Continue(installed))
}

/// Each code a part that `action` over `forms` holds waits for asked of the operator, but those
/// of what `installed` holds, whose install asked them; each that could not be entered said with
/// what the installs left.
pub(super) async fn coded(ctx: &Ctx, forms: &[String], action: &Action, installed: &mut Brought) {
    let services = &installed.services;
    let among = |one: &Awaited| {
        let held = match action {
            Action::Start(named) if !named.is_empty() => {
                one.services.iter().any(|service| named.contains(service))
            }
            _ => {
                let joins = &one.installed.forms;
                forms.is_empty()
                    || joins.is_empty()
                    || joins.iter().any(|form| forms.contains(form))
            }
        };
        held && !one
            .services
            .iter()
            .any(|service| services.contains(service))
    };
    let unsettled = crate::app::plugins::uncoded::asked(ctx, &among).await;
    installed.unsettled.extend(unsettled);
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

#[cfg(test)]
mod tests;
