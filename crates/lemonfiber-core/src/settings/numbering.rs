//! Which service keeps the plain name where two would name a credential alike.
//!
//! A credential is named for the capability its service provides, so the second service of
//! one capability needs a number in its name. Each service is given its number the first
//! time it is found here and keeps it, so the first keeps the plain name whatever comes
//! after it. Those found at the same moment are numbered in one order: the stack's own as
//! its manifest lists them, then the installed ones by their plugin's id.

use crate::app::Ctx;
use crate::config::credentials::{Ordinals, ORDINALS_KEY};
use crate::config::store::{self, Failure};
use crate::config::CREDENTIAL_SUFFIXES;
use crate::journal::{Change, Kind};

/// Record the ordinal of every service of the stack here that has none recorded yet,
/// journalled as the project's own upkeep, so it is never taken for the run beside it.
///
/// # Errors
///
/// Where the environment file or the journal cannot be read or written.
pub(crate) fn numbered(ctx: &Ctx) -> Result<(), Failure> {
    let Some(env) = ctx
        .settings
        .env_file
        .as_deref()
        .filter(|env| !ctx.dry_run && env.exists())
    else {
        return Ok(());
    };
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        return Ok(());
    };
    let Some(paths) = crate::app::targets::layout(ctx) else {
        return Ok(());
    };
    let fillers = crate::app::targets::fillers_here(ctx, &manifest);
    let mut ordinals: Ordinals = fillers.ordinals().clone();
    for (service, capability, ordinal) in CREDENTIAL_SUFFIXES
        .into_iter()
        .flat_map(|holds| fillers.numbering(holds))
    {
        if ordinals.of(&service, &capability).is_none() {
            ordinals.record(&service, &capability, ordinal);
        }
    }
    if &ordinals == fillers.ordinals() {
        return Ok(());
    }
    let current = ordinals.written();
    let change = Change {
        at: ctx.stamp(),
        operation: crate::app::project::OPERATION.to_owned(),
        target: ORDINALS_KEY.to_owned(),
        kind: Kind::Set {
            key: ORDINALS_KEY.to_owned(),
            previous: store::read(env)?.get(ORDINALS_KEY).map(str::to_owned),
            current: current.clone(),
        },
    };
    crate::app::recover::journalled(&paths.journal(), &[change])?;
    store::set(env, ORDINALS_KEY, &current)
}

#[cfg(test)]
mod tests;
