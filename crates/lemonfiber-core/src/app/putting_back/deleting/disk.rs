//! What stands on this machine's disk of the files a curator names.
//!
//! The places come from a plugin, so each is taken only where it lies beneath the data root
//! once every link on the way to it is resolved. A count follows no link, opens no file, and
//! ends at a number of entries and a time. Nothing here writes or deletes.

use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use crate::app::Ctx;
use crate::reconfigure::relocating::MOUNT;
use crate::space::{Counting, Tally};

/// How many entries one count meets before it ends without an answer.
pub(super) const MOST: usize = 100_000;

/// How long one count takes before it ends without an answer.
const LONGEST: Duration = Duration::from_secs(10);

/// Said where files cannot be read on this machine.
pub(super) const UNREADABLE: &str = "they could not be read on this machine";

/// Said where a curator names a place that is not beneath the data root.
const OUTSIDE: &str = "its curator named a place outside the data folder";

/// Said where a place a curator names is not there.
pub(super) const UNFOUND: &str = "not all of them were found where its curator says they are";

/// Said where a count ended at its bound.
pub(super) const TOO_MUCH: &str = "there is more there than lemonfiber counts at once";

/// Where the places `held` names, as a curator sees them through the mounted data root, are
/// on this machine, one within another left out.
///
/// # Errors
///
/// Why they are not known, where one of them is not beneath the data root or not there.
pub(super) async fn here(ctx: &Ctx, held: &[String]) -> Result<Vec<PathBuf>, &'static str> {
    let files = &ctx.seams.filesystem;
    let root = crate::app::targets::data_root(ctx).ok_or(UNREADABLE)?;
    let root = files.canonicalize(&root).await.map_err(|_| UNREADABLE)?;
    let mut at: Vec<PathBuf> = Vec::new();
    for path in held {
        let within = beneath(path).ok_or(OUTSIDE)?;
        let resolved = files.canonicalize(&root.join(within)).await;
        let resolved = resolved.map_err(|_| UNFOUND)?;
        if resolved == root || !resolved.starts_with(&root) {
            return Err(OUTSIDE);
        }
        if !at.iter().any(|other| resolved.starts_with(other)) {
            at.retain(|other| !other.starts_with(&resolved));
            at.push(resolved);
        }
    }
    Ok(at)
}

/// `path` from the mounted data root down, or nothing where it is not written as a place
/// beneath it.
fn beneath(path: &str) -> Option<&Path> {
    let within = Path::new(path).strip_prefix(MOUNT).ok()?;
    let named = within
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    (named && within.components().next().is_some()).then_some(within)
}

/// What stands at `paths`, each a file or a folder with everything in it.
///
/// # Errors
///
/// Why it is not known, where one of them cannot be read or there is more than one count
/// meets.
pub(super) async fn standing(ctx: &Ctx, paths: &[PathBuf]) -> Result<Tally, &'static str> {
    tokio::time::timeout(LONGEST, counted(ctx, paths))
        .await
        .unwrap_or(Err(TOO_MUCH))
}

/// [`standing`], with no end to how long it takes.
async fn counted(ctx: &Ctx, paths: &[PathBuf]) -> Result<Tally, &'static str> {
    let occupancy = &ctx.seams.occupancy;
    let mut counting = Counting::default();
    let mut tally = Tally::default();
    let mut met = 0;
    for path in paths {
        let (mut walk, alone) = if let Ok(walk) = occupancy.beneath(path).await {
            (walk, false)
        } else {
            let folder = path.parent().ok_or(UNREADABLE)?;
            let walk = occupancy.beneath(folder).await.map_err(|_| UNREADABLE)?;
            (walk, true)
        };
        let before = tally.files;
        while let Some(found) = walk.recv().await {
            met += 1;
            if met > MOST {
                return Err(TOO_MUCH);
            }
            if !alone || found.path == *path {
                counting.add(&found, &mut tally);
            }
        }
        if alone && tally.files == before {
            return Err(UNREADABLE);
        }
    }
    Ok(tally)
}
