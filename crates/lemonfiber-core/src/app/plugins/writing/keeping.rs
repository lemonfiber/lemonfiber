//! What an install keeps beside the secrets files before it writes one, so putting it back
//! can return each and take its containers off.

use std::path::Path;

use crate::error::{Diagnose as _, Problem};
use crate::instant::Instant;
use crate::plugin::Installed;

use super::super::super::Ctx;
use super::{made, made_whole, unwritable};

/// Keep what the secrets file at `path`, where one is there already, holds before it is
/// written with `variables`, so putting the install back returns it.
///
/// # Errors
///
/// Where what it holds could not be read or kept: it is not written then.
pub(super) fn held_before(
    ctx: &Ctx,
    (plugin, stamp, journal): (&str, Instant, &Path),
    path: &Path,
    variables: &[crate::plugin::Variable],
) -> Result<(), Box<Problem>> {
    if !path.exists() {
        return Ok(());
    }
    let held = crate::settings::before::of(path, variables)
        .map_err(|why| Box::new(unwritable(path, &why)))?;
    let copy = crate::settings::before::copy_of(path);
    beside(ctx, (plugin, stamp, journal), &copy, &held)
}

/// Keep `would`'s record beside the secrets files until the register holds it, so putting
/// back an install that got no further can take its containers off.
///
/// # Errors
///
/// Where there is nowhere to keep it, or it could not be written.
pub(in crate::app::plugins) fn begun(
    ctx: &Ctx,
    would: &Installed,
    stamp: Instant,
) -> Result<(), Box<Problem>> {
    let (paths, at) = crate::app::targets::layout(ctx)
        .zip(crate::settings::before::record_of(ctx, &would.plugin))
        .ok_or_else(|| Box::new(crate::config::store::Failure::Nowhere.problem()))?;
    let record =
        serde_json::to_vec(would).map_err(|why| Box::new(unwritable(&at, &why.to_string())))?;
    beside(ctx, (&would.plugin, stamp, &paths.journal()), &at, &record)
}

/// Write `content` at `path` beside the secrets files, journalled as made by this run whether
/// or not one before it left a file there.
fn beside(
    ctx: &Ctx,
    (plugin, stamp, journal): (&str, Instant, &Path),
    path: &Path,
    content: &[u8],
) -> Result<(), Box<Problem>> {
    if path.exists() {
        crate::app::recover::journalled(journal, &[made(plugin, path, stamp)])
            .map_err(|failure| Box::new(failure.problem()))?;
    }
    let within = crate::within::directory_of(path);
    made_whole(ctx, plugin, stamp, journal, (path, within), Some(content))
}
