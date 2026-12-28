//! What a restore forgets of who holds the parts it puts back, once its archive is staged
//! and before anything is overwritten.

use std::sync::{Arc, OnceLock};

use crate::archive::{Fault, Ready};
use crate::backup::Scope;
use crate::error::{Diagnose as _, Problem};
use crate::seed::run::owning::{resting, unrestoring, Replaced, Unforgotten};

use super::super::Ctx;
use super::refusals::{unforgotten, unread, unrestored};

/// What the forgetting a restore ran came to: why it failed, where it did, and what it
/// wrote over, where it wrote.
pub(super) struct Forgot {
    refusal: Arc<OnceLock<Problem>>,
    replaced: Arc<OnceLock<Replaced>>,
}

impl Forgot {
    /// The refusal for a forgetting that failed, where it did.
    pub(super) fn refusal(&self) -> Option<Problem> {
        self.refusal.get().cloned()
    }

    /// Put the record back as it was before the forgetting, where it wrote over it.
    ///
    /// # Errors
    ///
    /// Returns the refusal for a record that could not be written back.
    pub(super) fn undone(&self) -> Result<(), Box<Problem>> {
        self.replaced.get().map_or(Ok(()), |replaced| {
            replaced
                .undone()
                .map_err(|failure| Box::new(unrestored(&failure.problem())))
        })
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
pub(super) fn forgetting(ctx: &Ctx, scope: &Scope) -> Result<(Ready, Forgot), Box<Problem>> {
    let services = match scope {
        Scope::Service { name } => {
            let register = super::super::plugins::read(ctx).ok();
            let installed = register.as_ref().map(crate::plugin::Register::installed);
            resting(installed, name)
        }
        Scope::WholeStack | Scope::Existing { .. } => None,
    };
    let left = unrestoring(ctx, services).map_err(|_| Box::new(unread()))?;
    let forgot = Forgot {
        refusal: Arc::new(OnceLock::new()),
        replaced: Arc::new(OnceLock::new()),
    };
    let (refusal, replaced) = (Arc::clone(&forgot.refusal), Arc::clone(&forgot.replaced));
    let ready: Ready = Box::new(move |_| {
        let Some(left) = left else {
            return Ok(());
        };
        match left.done() {
            Ok(wrote) => {
                if let Some(wrote) = wrote {
                    let _ = replaced.set(wrote);
                }
                Ok(())
            }
            Err(why) => {
                let _ = refusal.set(match why {
                    Unforgotten::Unread => unread(),
                    Unforgotten::Unwritten(failure) => unforgotten(&failure.problem()),
                });
                Err(Fault::new(
                    "the record of who holds the services restored was not forgotten",
                ))
            }
        }
    });
    Ok((ready, forgot))
}
