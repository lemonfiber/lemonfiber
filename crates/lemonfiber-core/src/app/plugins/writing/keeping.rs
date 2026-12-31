//! What an install keeps beside the secrets files before it writes one, so putting it back
//! can return each and take its containers off.

use std::path::Path;

use crate::error::Problem;
use crate::instant::Instant;
use crate::plugin::Installed;
use crate::settings::before::{Begun, Stood};

use super::super::super::Ctx;
use super::super::following::diagnosed;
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
    let held = crate::settings::before::of(path, variables).map_err(unkept(path))?;
    let copy = crate::settings::before::copy_of(path);
    beside(ctx, (plugin, stamp, journal), &copy, &held)
}

/// Keep `would`'s record beside the secrets files until the register holds it, with what `stood`
/// in its place, so putting back an install that got no further can take its containers off.
///
/// # Errors
///
/// Where there is nowhere to keep it, or it could not be written.
pub(in crate::app::plugins) fn begun(
    ctx: &Ctx,
    (would, stood): (&Installed, Option<Vec<Stood>>),
    stamp: Instant,
) -> Result<(), Box<Problem>> {
    let held = crate::app::targets::layout(ctx)
        .zip(crate::settings::before::record_of(ctx, &would.plugin))
        .ok_or(crate::config::store::Failure::Nowhere);
    let (paths, at) = held.as_ref().map_err(diagnosed)?;
    crate::settings::before::set_aside(ctx, &would.plugin).map_err(unkept(at))?;
    let begun = Begun {
        installed: would.clone(),
        stood,
    };
    let record = serde_json::to_vec(&begun)
        .map_err(std::io::Error::from)
        .map_err(unkept(at))?;
    beside(ctx, (&would.plugin, stamp, &paths.journal()), at, &record)
}

/// The refusal of an install that could not keep what goes at `path`, for why it could not.
fn unkept(path: &Path) -> impl FnOnce(std::io::Error) -> Box<Problem> + '_ {
    move |why| Box::new(unwritable(path, &why.to_string()))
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
            .as_ref()
            .map_err(diagnosed)?;
    }
    let within = crate::within::directory_of(path);
    made_whole(ctx, plugin, stamp, journal, (path, within), Some(content))
}
