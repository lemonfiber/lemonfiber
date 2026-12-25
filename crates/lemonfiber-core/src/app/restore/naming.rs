//! Whether a restore of one service names a service this machine runs.

use crate::backup::Scope;
use crate::error::{Diagnose as _, Problem};

use super::super::Ctx;
use super::refusals::unknown_service;

/// Refuse a restore of one service whose name is not exactly one this machine runs: one
/// of the stack's services or of an installed plugin's.
///
/// # Errors
///
/// Returns, for a name neither runs, the refusal saying the stack could not be read where
/// it could not, else the one saying the installed plugins could not be read where they
/// could not, else the refusal for a service this machine does not run.
pub(super) fn known(ctx: &Ctx, scope: &Scope) -> Result<(), Box<Problem>> {
    let Scope::Service { name } = scope else {
        return Ok(());
    };
    let stack = ctx.stack.manifest();
    let register = super::super::plugins::read(ctx);
    let stacked = stack
        .as_ref()
        .is_ok_and(|manifest| manifest.services.iter().any(|service| &service.id == name));
    let installed = register.as_ref().is_ok_and(|register| {
        register
            .installed()
            .iter()
            .flat_map(|one| &one.services)
            .any(|placed| &placed.service == name)
    });
    if stacked || installed {
        return Ok(());
    }
    match (stack, register) {
        (Err(unread), _) => Err(Box::new(unread.problem())),
        (Ok(_), Err(unread)) => Err(unread),
        (Ok(_), Ok(_)) => Err(Box::new(unknown_service(name))),
    }
}
