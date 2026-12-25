//! What a restore forgets of who holds the parts it puts back, once its archive is staged
//! and before anything is overwritten.

use std::sync::{Arc, OnceLock};

use crate::archive::{Fault, Ready};
use crate::backup::Scope;
use crate::error::{Diagnose as _, Problem};
use crate::seed::run::owning::{resting, unrestoring, Unforgotten};

use super::super::Ctx;
use super::refusals::{unforgotten, unread};

/// Why the forgetting a restore ran failed, where it did.
pub(super) struct Unwritten(Arc<OnceLock<Problem>>);

impl Unwritten {
    /// The refusal for a forgetting that failed, where it did.
    pub(super) fn refusal(&self) -> Option<Problem> {
        self.0.get().cloned()
    }
}

/// The forgetting a restore of `scope` at `ctx` runs once every entry is staged and before
/// any is committed, and where it says why that failed. Of one service it forgets that
/// service and each service whose own `joins` or `with` reach it; of the whole stack or an
/// existing setup, every service.
///
/// # Errors
///
/// Returns the refusal for a baseline that is there but could not be read.
pub(super) fn forgetting(ctx: &Ctx, scope: &Scope) -> Result<(Ready, Unwritten), Box<Problem>> {
    let services = match scope {
        Scope::Service { name } => {
            let register = super::super::plugins::read(ctx).ok();
            let installed = register.as_ref().map(crate::plugin::Register::installed);
            resting(installed, name)
        }
        Scope::WholeStack | Scope::Existing { .. } => None,
    };
    let left = unrestoring(ctx, services).map_err(|_| Box::new(unread()))?;
    let unwritten = Arc::new(OnceLock::new());
    let kept = Arc::clone(&unwritten);
    let ready: Ready = Box::new(move || {
        left.map_or(Ok(()), |left| {
            left.done().map_err(|why| {
                let _ = kept.set(match why {
                    Unforgotten::Unread => unread(),
                    Unforgotten::Unwritten(failure) => unforgotten(&failure.problem()),
                });
                Fault::new("the record of who holds the services restored was not forgotten")
            })
        })
    });
    Ok((ready, Unwritten(unwritten)))
}
