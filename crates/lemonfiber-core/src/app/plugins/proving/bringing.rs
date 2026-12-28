//! Bringing a plugin's containers up where a failure is the caller's to put back.

use std::path::Path;

use super::readying::{pulled, readied};
use super::{invocation, Addressed};
use crate::app::Ctx;
use crate::plugin::Installed;
use crate::stack::compose::Action;

/// Bring the plugin's containers but each of `held` up, answering with why not where they
/// did not come.
///
/// For an update rather than an install. [`started`] puts the install back when the
/// engine refuses, which is right for an install and wrong for an update: what an
/// update starts is either the new version — whose reversal the update carries out
/// itself, beside putting the old one back — or the old version being put back, where
/// the only thing worse than it not starting is a reversal that took its files away
/// again for not starting.
pub(crate) async fn up(
    ctx: &Ctx,
    installed: &Installed,
    stack: &Path,
    held: &[String],
) -> Option<String> {
    up_from(ctx, installed, stack, held, None).await
}

/// [`up`], from the project written at `project` in place of the stack's own where one is.
pub(crate) async fn up_from(
    ctx: &Ctx,
    installed: &Installed,
    stack: &Path,
    held: &[String],
    project: Option<&Path>,
) -> Option<String> {
    let addressed = Addressed::of(ctx, installed);
    let services = addressed.but(held);
    if services.is_empty() {
        return None;
    }
    let services = crate::app::project::with_running_insiders(ctx, &services).await;
    let start = Action::Start(services.clone());
    if let Err(refused) = readied(
        ctx,
        (installed, &addressed, stack),
        (&start, &services),
        &[],
    )
    .await
    {
        return Some(refused.summary);
    }
    let own = stack.join(crate::project::FILE).display().to_string();
    let mut command = invocation(ctx, &addressed, stack, &start);
    for (word, at) in command.iter_mut().zip(project.into_iter().cycle()) {
        if *word == own {
            *word = at.display().to_string();
        }
    }
    match pulled(ctx, &command).await {
        Ok(output) if output.succeeded() => None,
        Ok(refused) => Some(format!(
            "the container engine refused to start it: {}",
            refused.stderr.trim()
        )),
        Err(why) => Some(why.to_string()),
    }
}
