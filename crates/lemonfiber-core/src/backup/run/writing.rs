//! Writing one archive: the room for it measured, then what it copies written.

use std::path::Path;
use std::sync::Arc;

use super::refusing::{no_room, not_measured, not_written, nowhere_to_keep};
use super::{HEADROOM, data_root, filled};
use crate::app::Ctx;
use crate::archive::{Archive, Space};
use crate::backup::{Manifest, Plan};
use crate::copying::{Meter, Starting, What};
use crate::error::Problem;
use crate::instant::Instant;

/// The room `plan` would take in an archive written beneath `dir`, against what is free.
///
/// # Errors
///
/// Where it could not be measured, or would not fit.
pub(super) async fn roomy(
    archive: &dyn Archive,
    dir: &Path,
    plan: &Plan,
) -> Result<Space, Box<Problem>> {
    let space = archive
        .space(dir, &plan.items)
        .await
        .map_err(|fault| Box::new(not_measured(&fault)))?;
    if space.fits(HEADROOM) {
        Ok(space)
    } else {
        Err(Box::new(no_room(space)))
    }
}

/// Write what `plan` copies into the archive at `dest`, described by `manifest`, its
/// reading kept as it goes.
///
/// # Errors
///
/// Where it could not be written.
pub(super) async fn packed(
    archive: &dyn Archive,
    (dest, manifest): (&Path, &Manifest),
    plan: &Plan,
    space: Space,
    starting: &Starting,
) -> Result<(), Box<Problem>> {
    let meter = starting.begin(What::Backup, plan.scope.clone(), space.needed, plan.areas());
    let written = archive
        .write(
            dest,
            manifest,
            &plan.items,
            Arc::clone(&meter) as Arc<dyn Meter>,
        )
        .await;
    drop(meter);
    written.map_err(|fault| Box::new(not_written(&fault)))
}

/// Write what `plan` copies into an archive at `dest`, taken at `stamp`: the room for it
/// measured first, and nothing pruned, since whoever asked decides how long it is kept.
/// Answers where in the archive each item that held a file lies, with how many bytes all of them
/// hold, and none written where no item did.
///
/// # Errors
///
/// Where this run has nowhere it knows to keep an archive, an item that is there could not
/// be read, the room could not be measured or is not there, or the archive could not be
/// written.
pub(crate) async fn set_aside(
    ctx: &Ctx,
    plan: Plan,
    dest: &Path,
    stamp: Instant,
) -> Result<(Vec<String>, u64), Box<Problem>> {
    let archives = ctx
        .archives
        .as_ref()
        .ok_or_else(|| Box::new(nowhere_to_keep()))?;
    let archive = archives.vault.as_ref();
    let held = filled(archive, &plan.items).await?;
    let (plan, _) = plan.holding(held, &[]);
    if plan.items.is_empty() {
        return Ok((Vec::new(), 0));
    }
    let space = roomy(archive, crate::within::directory_of(dest), &plan).await?;
    let manifest = Manifest::describe(&plan, env!("CARGO_PKG_VERSION"), stamp, data_root(ctx));
    packed(archive, (dest, &manifest), &plan, space, &Starting::of(ctx)).await?;
    let areas = plan.areas().into_iter().map(|(area, _)| area).collect();
    Ok((areas, space.needed))
}
