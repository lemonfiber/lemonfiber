//! Starting an installing plugin's services: what the one gate and the engine are asked
//! first, and the start run again while a registry refuses an image for its rate limit.

use std::path::Path;

use super::{invocation, Addressed};
use crate::app::project::picturing;
use crate::app::Ctx;
use crate::error::Problem;
use crate::plugin::Installed;
use crate::stack::compose::Action;

/// What starting the plugin's services with `command` came to, run again while a registry
/// refuses an image for its rate limit.
///
/// # Errors
///
/// Where the program could not be run, or the registry still refused after every try.
pub(super) async fn pulled(
    ctx: &Ctx,
    command: &[String],
) -> Result<crate::ports::process::Output, crate::app::engine::registry::Unrun> {
    crate::app::engine::registry::ran(ctx.narrator.as_ref(), &|| ctx.seams.runner.run(command))
        .await
}

/// Pass `start` of `services` of `installed` through the one gate, let go of what it
/// addresses, give each whose page shows pictures those it shows, bring every container of
/// the project onto its service's networks, take away first each one the start creates
/// again, those of `displaced` among them, and write down the release each starts at.
///
/// # Errors
///
/// Where the gate refused the start, what the start addresses could not be let go of, a
/// picture could not be written, a container it creates again could not be taken away, or a
/// release could not be written down.
pub(super) async fn readied(
    ctx: &Ctx,
    (installed, addressed, stack): (&Installed, &Addressed, &Path),
    (start, services): (&Action, &[String]),
    displaced: &[String],
) -> Result<(), Box<Problem>> {
    let proving = crate::app::engine::Chooser::Proving;
    crate::app::engine::admitted(ctx, start, Some(installed), proving)?;
    crate::app::engine::before(ctx, start, services)?;
    let installing = (std::slice::from_ref(installed), Some(installed));
    picturing::renewed(ctx, installing, services, displaced, |gone| {
        invocation(ctx, addressed, stack, &Action::Remove(gone))
    })
    .await?;
    crate::app::dating::noting::starting(ctx, std::slice::from_ref(installed), services)
}
