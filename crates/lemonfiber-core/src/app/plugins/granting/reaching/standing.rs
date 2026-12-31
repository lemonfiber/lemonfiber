//! Whether each fence stands as the one its service's grant and the core's port call for, and
//! creating again each that does not.

use lemonfiber_manifest::Manifest;

use super::{created_again, every, Reaching};
use crate::app::Ctx;
use crate::doctor::reaching::{Read, Reads};
use crate::error::Reason;

/// Whether the fence of `one` is another than the one its grant and where the core listens now
/// call for: the project on disk hands it another opening, or its container was created from
/// another entry than the project on disk holds.
async fn older(ctx: &Ctx, one: &Reaching, project: &str) -> bool {
    let fence_of = |service| crate::project::document::fence_of(project, service);
    let Some(fence) = one.grant.reaching().and_then(fence_of) else {
        return false;
    };
    let handed = crate::project::document::environment(project, &fence, crate::fence::CORE);
    let calls_for = crate::listener::opening(ctx)
        .ok()
        .filter(|_| one.granted)
        .map(|opening| opening.to_string());
    handed != calls_for || crate::app::project::outdated(ctx, &fence).await
}

/// Create again each fence `reaching` has a service behind that is older than what it is to let through, its
/// service with it, where either runs: what a seed owes once the core's port or a grant
/// changed. Why one was not, where one was not; nothing on a rehearsal.
pub(crate) async fn brought_up_to_date(ctx: &Ctx, reaching: &[Reaching]) -> Option<Reason> {
    if ctx.dry_run {
        return None;
    }
    let project = crate::app::project::held(ctx)?;
    let mut again = Vec::new();
    for one in reaching {
        if older(ctx, one, &project).await {
            again.extend(one.grant.reaching().map(str::to_owned));
        }
    }
    if again.is_empty() {
        return None;
    }
    created_again(ctx, &again).await
}

/// What reaches the core from behind a fence here, read each time the doctor asks.
pub(crate) struct ReadHere {
    /// Where the record of what is installed and the project are read.
    ctx: Ctx,
    /// The stack's manifest.
    stack: Manifest,
}

impl ReadHere {
    /// What stands over `stack` and every installed plugin, read through `ctx`.
    pub(crate) fn of(ctx: &Ctx, stack: &Manifest) -> Self {
        Self {
            ctx: ctx.clone(),
            stack: stack.clone(),
        }
    }
}

#[async_trait::async_trait]
impl Reads for ReadHere {
    async fn read(&self) -> Result<Read, String> {
        let ctx = &self.ctx;
        let register = crate::app::plugins::read(ctx).map_err(|problem| problem.summary)?;
        let project = crate::app::project::held(ctx).unwrap_or_default();
        let mut reaching = Vec::new();
        for one in every(ctx, &self.stack, register.installed()) {
            reaching.push(crate::doctor::reaching::Reaching {
                older: older(ctx, &one, &project).await,
                service: one.grant.reaching().unwrap_or_default().to_owned(),
                granted: one.granted,
                plugin: one.plugin,
            });
        }
        if !reaching.iter().any(|one| one.granted) {
            return Ok(Read {
                reaching,
                ..Read::default()
            });
        }
        Ok(Read {
            reaching,
            opening: Some(crate::listener::opening(ctx).map(|opening| opening.to_string())),
            silent: crate::listener::answers(ctx).await.err(),
        })
    }
}

#[cfg(test)]
mod tests;
