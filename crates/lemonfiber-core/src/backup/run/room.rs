//! The room for an archive another act writes, and the refusals of one it could not.

use std::path::Path;

use super::refusing::{no_room, not_measured, not_written, nowhere_to_keep};
use super::HEADROOM;
use crate::app::Ctx;
use crate::archive::{Fault, Space};
use crate::error::Problem;

/// Whether an archive of `needed` bytes fits beneath `dir`, as a backup is held to it.
///
/// # Errors
///
/// Where this run has nowhere it knows to keep an archive, or the room could not be measured
/// or is not there.
pub(crate) async fn roomy(ctx: &Ctx, dir: &Path, needed: u64) -> Result<(), Box<Problem>> {
    let archives = ctx
        .archives
        .as_ref()
        .ok_or_else(|| Box::new(nowhere_to_keep()))?;
    let measured = archives.vault.space(dir, &[]).await;
    let free = measured.map_err(|fault| Box::new(not_measured(&fault)))?;
    let space = Space { needed, ..free };
    if space.fits(HEADROOM) {
        Ok(())
    } else {
        Err(Box::new(no_room(space)))
    }
}

/// The refusal of an archive that could not be written, for `why`.
pub(crate) fn unwritten(why: String) -> Problem {
    not_written(&Fault::new(why))
}
