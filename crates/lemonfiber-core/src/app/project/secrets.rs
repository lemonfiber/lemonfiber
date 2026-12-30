//! Each service's own secrets file: every variable its environment names a secret for,
//! with the value read from where it is held, in a file no container mounts.

use std::path::PathBuf;

use lemonfiber_manifest::Manifest;

use super::super::Ctx;
use crate::config::store::{self, Failure};
use crate::plugin::Installed;
use crate::settings::Resolved;

/// Write the secrets file of every service of the stack and of `installed` whose
/// environment names a secret.
///
/// # Errors
///
/// Where a store cannot be read or a file cannot be written.
pub(crate) fn written(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[Installed],
) -> Result<(), Failure> {
    crate::settings::before::swept(ctx);
    for (path, text) in every(ctx, manifest, installed)? {
        store::write(&path, &text)?;
    }
    Ok(())
}

/// Each secrets file [`written`] would write that does not hold already what it would.
///
/// # Errors
///
/// Where a store cannot be read.
pub(crate) fn unwritten(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[Installed],
) -> Result<Vec<PathBuf>, Failure> {
    let every = every(ctx, manifest, installed)?.into_iter();
    Ok(every
        .filter(|(path, text)| {
            lemonfiber_platform::fs::text(path).ok().as_deref() != Some(text.as_str())
        })
        .map(|(path, _)| path)
        .collect())
}

/// Every secrets file by its path, with what lemonfiber writes in it.
///
/// # Errors
///
/// Where a store cannot be read.
fn every(
    ctx: &Ctx,
    manifest: &Manifest,
    installed: &[Installed],
) -> Result<Vec<(PathBuf, String)>, Failure> {
    let resolved = Resolved::of(ctx, Some(manifest), installed);
    crate::settings::files::every_file(Some(manifest), installed, &resolved)
        .into_iter()
        .map(|(_, path, variables)| Ok((path, crate::settings::text(ctx, &variables)?)))
        .collect()
}
