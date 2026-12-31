//! What a start does before it writes the project: it installs what its forms offer to
//! install, and is refused where the engine cannot hold a fence it needs; and what it would
//! run into and creates again.

use std::ops::ControlFlow;

use super::installing::Brought;
use super::{installing, keeps_running, readied, starts, unheld, Readied};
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
        let Readied { report, .. } =
            Box::pin(readied(&ctx.clone().rehearsing(), forms, action, false)).await?;
        if offer.is_some() {
            unheld::refused(ctx, forms, action, &offline.coming).await?;
        }
        match Box::pin(installing::answer(ctx, offline, offer, approved)).await? {
            installing::Answered::Unanswered(offline) => {
                return Ok(ControlFlow::Break(LifecycleReport {
                    watched: crate::seed::run::unwatching(ctx, forms, &[]).await,
                    created_again: report.created_again,
                    created_again_unread: report.created_again_unread,
                    narrowed: crate::app::autostart::narrowing(ctx, action, forms),
                    ..installing::unstarted(action.name(), report.plan, offline)
                }));
            }
            installing::Answered::Installed(brought) => {
                installed = brought.after(&report);
            }
        }
    }
    if installed.services.is_empty() {
        unheld::refused(ctx, forms, action, &[]).await?;
    }
    Ok(ControlFlow::Continue(installed))
}

/// What a start would run into and does before it runs.
#[derive(Default)]
pub(super) struct Binding {
    /// Each host port it wants that something else holds.
    pub(super) port_conflicts: Vec<crate::model::ConflictReport>,
    /// The networks it takes away.
    pub(super) sweep: crate::app::project::Sweep,
    /// The volumes it copies.
    pub(super) copies: crate::app::project::Copies,
    /// Each stopped container it creates again before it starts, as a restart does too, with
    /// each service inside its network; and why that cannot be said of every one.
    pub(super) again: crate::app::project::Loosened,
}

/// What `action` would run into and does before it runs `starting` of the services it
/// `addressed`, its networks as `networking` has them. A rehearsal is told as a real start is.
/// Nothing for an action that starts nothing.
pub(super) async fn binding(
    ctx: &Ctx,
    action: &Action,
    (manifest, topology): (&lemonfiber_manifest::Manifest, &crate::topology::Topology),
    (starting, addressed): (&[String], &[String]),
    networking: &crate::app::project::Networking,
) -> Binding {
    let mut binding = Binding::default();
    if starts(action) {
        let ends = ending(ctx, manifest);
        let topology = ends.as_ref().unwrap_or(topology);
        binding.port_conflicts =
            crate::app::preflight::conflicting_ports(ctx, manifest, starting).await;
        binding.sweep = crate::app::project::swept(ctx, topology).await;
        binding.copies = crate::app::project::copies(ctx, manifest).await;
    }
    if keeps_running(action) {
        let going = networking.taken(&binding.sweep);
        binding.again = crate::app::project::loosened(ctx, addressed, &going).await;
    }
    binding
}

/// Where the project ends once a rehearsed start has installed what it offers: nothing where
/// it offers nothing, and for a start carried out, which has installed it by then.
fn ending(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Option<crate::topology::Topology> {
    if !ctx.dry_run {
        return None;
    }
    let register = crate::app::plugins::read(ctx).ok()?;
    crate::app::project::coming(ctx, manifest, register.installed())
}
