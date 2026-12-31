//! Starting an installing plugin's services: what the one gate and the engine are asked
//! first, and the start run again while a registry refuses an image for its rate limit.

use std::path::Path;

use super::{invocation, Addressed};
use crate::app::project::picturing;
use crate::app::Ctx;
use crate::error::Problem;
use crate::plugin::Installed;
use crate::stack::compose::Action;

/// What starting `services` of `installed` with `command` came to, run again while a registry
/// refuses an image for its rate limit.
///
/// # Errors
///
/// Where one of them mounts the data location and that is not there, or went meanwhile.
pub(super) async fn pulled(
    ctx: &Ctx,
    (installed, services): (&Installed, &[String]),
    command: &[String],
) -> Result<Pulled, Box<Problem>> {
    let launch = crate::app::engine::launching::Launch::of_a_plugin(ctx, installed, services);
    launch.tried(command).await?.whole()
}

/// What a start came to, or why it could not be run to the end.
type Pulled = Result<crate::ports::process::Output, crate::app::engine::registry::Unrun>;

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
    crate::app::engine::grounded::over_a_plugin(ctx, installed, |id| services.contains(id)).await?;
    let proving = crate::app::engine::Chooser::Proving;
    crate::app::engine::admitted(ctx, start, Some(installed), proving)?;
    crate::app::engine::before(ctx, start, services)?;
    let installing = (std::slice::from_ref(installed), Some(installed));
    picturing::renewed(ctx, installing, services, displaced, |gone| {
        invocation(ctx, addressed, stack, &Action::Remove(gone))
    })
    .await
}
