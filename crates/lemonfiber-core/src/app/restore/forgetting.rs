//! What a restore forgets of who holds the parts it puts back, once its archive is staged
//! and before anything is overwritten.

use crate::backup::Scope;
use crate::error::{Diagnose as _, Problem};
use crate::seed::run::owning::{resting, unrestoring, Forgetting, Replaced, Unforgotten};

use super::super::Ctx;
use super::refusals::{unforgotten, unread};

/// The forgetting a restore of `scope` at `ctx` owes. Of one service it forgets that service
/// and each service whose own `joins` or `with` reach it; of the whole stack or an existing
/// setup, every service.
///
/// # Errors
///
/// Returns the refusal for a baseline that is there but could not be read.
pub(super) fn owed(ctx: &Ctx, scope: &Scope) -> Result<Option<Forgetting>, Box<Problem>> {
    let services = match scope {
        Scope::Service { name } => {
            let register = super::super::plugins::read(ctx).ok();
            let installed = register.as_ref().map(crate::plugin::Register::installed);
            resting(installed, name)
        }
        Scope::WholeStack | Scope::Existing { .. } => None,
    };
    unrestoring(ctx, services).map_err(|_| Box::new(unread()))
}

/// Forget what `owed` says, and answer what was written over, where anything was.
///
/// # Errors
///
/// Returns the refusal for a baseline that could not be read or written.
pub(super) fn done(owed: Option<Forgetting>) -> Result<Option<Replaced>, Box<Problem>> {
    let Some(owed) = owed else {
        return Ok(None);
    };
    owed.done().map_err(|why| {
        Box::new(match why {
            Unforgotten::Unread => unread(),
            Unforgotten::Unwritten(failure) => unforgotten(&failure.problem()),
        })
    })
}
