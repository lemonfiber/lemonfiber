//! What this machine calls itself, asked before a project is written that holds a service
//! told the addresses it answers at, where the household is handed that name. Asked again
//! every time, so a machine renamed since is written under the name it has now.

use lemonfiber_manifest::container::answering;
use lemonfiber_manifest::Service;

use super::super::Ctx;
use crate::plugin::Installed;

/// The file beneath the project directory holding what this machine last called itself.
pub(super) const NAMED: &str = "machine.name";

/// Ask this machine its name where a service of `stack`'s or of `installed`'s is told the
/// addresses it answers at and the household is handed the name, and keep it where the
/// project reads it; one that cannot be kept leaves the project written beside it to say so.
/// A rehearsal asks and keeps nothing.
pub(crate) async fn readied(ctx: &Ctx, stack: &[Service], installed: &[Installed]) {
    let told = stack
        .iter()
        .map(|service| &service.env)
        .chain(
            installed
                .iter()
                .flat_map(|one| &one.services)
                .map(|placed| &placed.fields.env),
        )
        .any(|env| answering::marked(env).is_some());
    let asked = !ctx.dry_run && told && crate::door::publishes_a_name(ctx.environment);
    if let Some(directory) = super::directory(ctx).filter(|_| asked) {
        let name = ctx.site.name().await.unwrap_or_default();
        super::telling::before(ctx, &directory, &name).await;
        let _ = super::fencing::kept(&directory.join(NAMED), &name);
    }
}

#[cfg(test)]
mod tests;
