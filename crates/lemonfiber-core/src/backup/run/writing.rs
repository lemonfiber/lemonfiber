//! Writing one archive: the room for it measured, then what it copies written.

use std::path::Path;
use std::sync::Arc;

use super::copied::{is_unread, Hands, Weighed};
use super::refusing::{no_room, not_measured, not_written, nowhere_to_keep};
use super::{data_root, filled, HEADROOM};
use crate::app::Ctx;
use crate::archive::{Archive, Contents, Fault, Space};
use crate::backup::{Manifest, Plan};
use crate::copying::{Meter, Starting, What};
use crate::error::Problem;
use crate::held::passage::passage;
use crate::instant::Instant;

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

/// Write what `plan` copies into an archive at `dest`, taken at `stamp`: the room for it
/// measured first, and nothing pruned, since whoever asked decides how long it is kept.
/// Answers where in the archive each item that held a file lies, with none written where no
/// item did.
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
) -> Result<Vec<String>, Box<Problem>> {
    let archives = ctx
        .archives
        .as_ref()
        .ok_or_else(|| Box::new(nowhere_to_keep()))?;
    let archive = archives.vault.as_ref();
    let held = filled(archive, &plan.items).await?;
    let (plan, _) = plan.holding(held, Vec::new(), &[]);
    if plan.items.is_empty() {
        return Ok(Vec::new());
    }
    let space = roomy(archive, crate::within::directory_of(dest), &plan, 0).await?;
    let manifest = Manifest::describe(&plan, env!("CARGO_PKG_VERSION"), stamp, data_root(ctx));
    let copy: (&Hands<'_>, &[Weighed]) = (&Hands::of(ctx), &[]);
    let begun = (space, &Starting::of(ctx));
    packed(archive, (dest, &manifest), &plan, copy, begun).await?;
    Ok(plan.areas().into_iter().map(|(area, _)| area).collect())
}
