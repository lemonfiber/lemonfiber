//! Bringing a plugin's containers up where a failure is the caller's to put back.

use std::path::Path;

use super::readying::{pulled, readied};
use super::{invocation, Addressed};
use crate::app::engine::Chooser;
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

/// [`up`], from the project `files` write in place of the stack's own where they are given,
/// with nothing that runs inside the network of one of its services and no label saying what
/// each container was created from, so the next start creates it again.
pub(crate) async fn up_from(
    ctx: &Ctx,
    installed: &Installed,
    stack: &Path,
    held: &[String],
    files: Option<&[String]>,
) -> Option<String> {
    let addressed = Addressed::of(ctx, installed);
    let mut services = addressed.but(held);
    if services.is_empty() {
        return None;
    }
    if files.is_none() {
        services = crate::app::project::with_running_insiders(ctx, &services).await;
    }
    let start = Action::Start(services.clone());
    let chooser = match files {
        Some(_) => Chooser::KeepingOut,
        None => Chooser::Proving,
    };
    if let Err(refused) = readied(
        ctx,
        (installed, &addressed, stack),
        (&start, &services),
        (&[], chooser),
    )
    .await
    {
        return Some(refused.summary);
    }
    let own = invocation(ctx, &addressed, stack, &start);
    let command = match files {
        Some(files) => crate::stack::compose::read_from(own, files),
        None => own,
    };
    match pulled(ctx, &command).await {
        Ok(output) if output.succeeded() => None,
        Ok(refused) => Some(format!(
            "the container engine refused to start it: {}",
            refused.stderr.trim()
        )),
        Err(why) => Some(why.to_string()),
    }
}
