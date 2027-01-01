//! The decline service of a stack, reached, and started again where it does not answer.

use std::sync::Arc;

use async_trait::async_trait;
use lemonfiber_contract::capabilities::invite::decline;

use super::Service;
use crate::app::Ctx;
use crate::app::invite::declining::here;
use crate::error::Diagnose as _;
use crate::ports::service::Declining;

/// The decline service of the stack this context runs.
pub(crate) struct Running(pub(crate) Ctx);

#[async_trait]
impl Service for Running {
    async fn reached(&self) -> Option<Arc<dyn Declining>> {
        here(&self.0).await
    }

    async fn started_again(&self) -> Result<(), String> {
        started_again(&self.0).await
    }
}

/// Start the service filling `invite.decline` again, as a restart a seed makes is.
async fn started_again(ctx: &Ctx) -> Result<(), String> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|unread| unread.problem().summary)?;
    let fillers = crate::app::targets::fillers_here(ctx, &manifest);
    let (filler, _) = fillers
        .filling(decline::CAPABILITY)
        .ok_or("nothing in this stack answers an invitation")?;
    crate::seed::run::restarting::restart(ctx, &filler.id).await
}

#[cfg(test)]
mod tests;
