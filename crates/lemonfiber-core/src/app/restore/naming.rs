//! Whether a restore of one service names a service this machine runs.

use crate::backup::Scope;
use crate::error::Problem;

use super::super::Ctx;
use super::refusals::unsafe_paths;

/// Refuse a restore of one service whose name is not exactly one this machine runs, where
/// what it runs can be read: the stack's services and every installed plugin's.
///
/// # Errors
///
/// Returns the refusal for an archive that would write outside where it should.
pub(super) fn known(ctx: &Ctx, scope: &Scope) -> Result<(), Box<Problem>> {
    let Scope::Service { name } = scope else {
        return Ok(());
    };
    match services(ctx) {
        Some(known) if !known.contains(name) => {
            Err(Box::new(unsafe_paths(std::slice::from_ref(name))))
        }
        _ => Ok(()),
    }
}

/// Every service the stack and the installed plugins run, where both can be read.
fn services(ctx: &Ctx) -> Option<Vec<String>> {
    let stack = ctx.stack.checked_manifest(ctx.today()).ok()?;
    let register = super::super::plugins::read(ctx).ok()?;
    let installed = register
        .installed()
        .iter()
        .flat_map(|one| &one.services)
        .map(|placed| placed.service.clone());
    Some(
        stack
            .services
            .into_iter()
            .map(|service| service.id)
            .chain(installed)
            .collect(),
    )
}
