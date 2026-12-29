//! What a start does before it writes the project: it installs what its forms offer to
//! install, is refused where the engine cannot hold a fence it needs, and keeps out of the
//! household's accounts whom the last restore left to be kept out.

use std::ops::ControlFlow;

use super::installing::Brought;
use super::{installing, readied, starts, unheld, Readied};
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
                let unstarted = installing::unstarted(action.name(), report.plan, offline);
                return Ok(ControlFlow::Break(unstarted));
            }
            installing::Answered::Installed(brought) => installed = brought,
        }
    }
    if installed.services.is_empty() {
        unheld::refused(ctx, forms, action, &[]).await?;
    }
    installed.household = Box::pin(household::settled(ctx, claim, true)).await;
    Ok(ControlFlow::Continue(installed))
}
