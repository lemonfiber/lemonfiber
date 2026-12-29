//! What a restore forgets of who holds the parts it puts back, once its archive is staged
//! and before anything is overwritten.

use serde::{Deserialize, Serialize};

use crate::app::dating::{bringing_back, noting};
use crate::backup::{Manifest, Scope};
use crate::error::{Diagnose as _, Problem};
use crate::seed::run::owning::{resting, unrestoring, Forgetting, Replaced, Unforgotten};

use super::super::Ctx;
use super::refusals::{unforgotten, unread, unrestored};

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

/// What a restore wrote over beside what it puts in place, as it was before.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct Wrote {
    /// The record of who holds each part, where it wrote over that.
    pub(super) forgot: Option<Replaced>,
    /// What was written down of the release its one service was started at, where it wrote over
    /// that.
    pub(super) dated: Option<noting::Replaced>,
}

impl Wrote {
    /// Put both back, each tried whatever came of the other.
    ///
    /// # Errors
    ///
    /// Returns the refusal where one could not be put back.
    pub(super) fn undone(&self) -> Result<(), Box<Problem>> {
        let dated = self.dated.as_ref().map_or(Ok(()), noting::Replaced::undone);
        let forgot = self.forgot.as_ref().map_or(Ok(()), |forgot| {
            forgot
                .undone()
                .map_err(|failure| Box::new(unrestored(&failure.problem())))
        });
        forgot.and(dated)
    }
}

/// Write what the archive that says of itself `manifest` brings with it: which release wrote the
/// data of the one service it holds, and what `owed` says is forgotten.
///
/// # Errors
///
/// Returns the refusal where one of the two could not be written, the other put back.
pub(super) fn written(
    ctx: &Ctx,
    manifest: &Manifest,
    owed: Option<Forgetting>,
) -> Result<Wrote, Box<Problem>> {
    let mut wrote = Wrote {
        forgot: None,
        dated: bringing_back::noting_it(ctx, manifest)?,
    };
    match done(owed) {
        Ok(forgot) => {
            wrote.forgot = forgot;
            Ok(wrote)
        }
        Err(why) => {
            wrote.undone()?;
            Err(why)
        }
    }
}

/// Forget what `owed` says, and answer what was written over, where anything was.
///
/// # Errors
///
/// Returns the refusal for a baseline that could not be read or written.
fn done(owed: Option<Forgetting>) -> Result<Option<Replaced>, Box<Problem>> {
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
