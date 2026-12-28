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

/// Run `command`, which fetches an image, again while a registry refuses it for its rate
/// limit.
///
/// # Errors
///
/// What the engine said of it, where it was not fetched.
pub(in crate::app::plugins) async fn fetched(ctx: &Ctx, command: &[String]) -> Result<(), String> {
    match pulled(ctx, command).await {
        Ok(output) if output.succeeded() => Ok(()),
        Ok(refused) => Err(refused.stderr.trim().to_owned()),
        Err(why) => Err(why.to_string()),
    }
}

/// Pass `start` of `services` of `installed` through the one gate, let go of what it
/// addresses, give each whose page shows pictures those it shows, bring every container of
/// the project onto its service's networks, and take away first each one the start creates
/// again, those of `displaced` among them.
///
/// # Errors
///
/// Where the gate refused the start, what the start addresses could not be let go of, a
/// picture could not be written, or a container it creates again could not be taken away.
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
    .await
}
