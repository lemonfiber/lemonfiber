//! Whether a restore of one service names a service this machine runs.

use crate::backup::Scope;
use crate::error::Problem;

use super::super::Ctx;
use super::refusals::unknown_service;

/// Refuse a restore of one service whose name is not exactly one this machine runs: one
/// of the stack's services or of an installed plugin's, of those that can be read.
///
/// # Errors
///
/// Returns the refusal for a service this machine does not run, or where neither the stack
/// nor the installed plugins can be read, the refusal saying the plugins could not be.
pub(super) fn known(ctx: &Ctx, scope: &Scope) -> Result<(), Box<Problem>> {
    let Scope::Service { name } = scope else {
        return Ok(());
    };
    let stack = ctx.stack.manifest().ok();
    let register = match super::super::plugins::read(ctx) {
        Err(unread) if stack.is_none() => return Err(unread),
        register => register.ok(),
    };
    let stacked = stack
        .into_iter()
        .flat_map(|manifest| manifest.services)
        .any(|service| &service.id == name);
    let installed = register.is_some_and(|register| {
        register
            .installed()
            .iter()
            .flat_map(|one| &one.services)
            .any(|placed| &placed.service == name)
    });
    if stacked || installed {
        Ok(())
    } else {
        Err(Box::new(unknown_service(name)))
    }
}
