//! Writing one archive: the room for it measured, then what it copies written.

use std::path::Path;
use std::sync::Arc;

use super::copied::{is_unread, Hands, Weighed};
use super::refusing::{no_room, not_measured, not_written};
use super::HEADROOM;
use crate::archive::{Archive, Contents, Fault, Space};
use crate::backup::{Manifest, Plan};
use crate::copying::{Meter, Starting, What};
use crate::error::Problem;
use crate::held::passage::passage;

/// The room the items of `plan` and the `taken` bytes of the services' files would take in an
/// archive written beneath `dir`, against what is free.
///
/// # Errors
///
/// Where it could not be measured, or would not fit.
pub(super) async fn roomy(
    archive: &dyn Archive,
    dir: &Path,
    plan: &Plan,
    taken: u64,
) -> Result<Space, Box<Problem>> {
    let mut space = archive
        .space(dir, &plan.items)
        .await
        .map_err(|fault| Box::new(not_measured(&fault)))?;
    space.needed = space.needed.saturating_add(taken);
    if space.fits(HEADROOM) {
        Ok(space)
    } else {
        Err(Box::new(no_room(space)))
    }
}

/// Write the archive at `dest`, described by `manifest`, with the items of `plan` and a copy of
/// `services` as they were weighed: the one read as this user and the other handed over by the
/// engine meanwhile, the reading kept as it goes.
///
/// # Errors
///
/// Returns the refusal for an archive that could not be written, in the words of whichever of
/// the two failed first.
pub(super) async fn packed(
    archive: &dyn Archive,
    (dest, manifest): (&Path, &Manifest),
    plan: &Plan,
    (hands, services): (&Hands<'_>, &[Weighed]),
    (space, starting): (Space, &Starting),
) -> Result<(), Box<Problem>> {
    let meter = starting.begin(What::Backup, plan.scope.clone(), space.needed, plan.areas());
    let told = || Arc::clone(&meter) as Arc<dyn Meter>;
    let (entrance, exit) = passage();
    let contents = Contents {
        items: plan.items.clone(),
        services: exit,
    };
    let (written, passed) = tokio::join!(
        archive.write(dest, manifest, contents, told()),
        hands.passed(services, dest, told(), entrance),
    );
    let fault = match (written, passed) {
        (Ok(()), _) => return Ok(()),
        (Err(_), Err(why)) if !is_unread(&why) => Fault::new(why.to_string()),
        (Err(fault), _) => fault,
    };
    Err(Box::new(not_written(&fault)))
}
