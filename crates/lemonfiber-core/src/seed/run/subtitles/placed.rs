//! What a subtitle finder placed, remembered while its curator holds the item, so it can
//! still be removed once the finder itself no longer knows of it.
//!
//! The finder says which files it placed and that each is still as it placed it. Beside
//! each, lemonfiber keeps a digest of what the file holds on this machine, and a file is
//! removed only while it still holds exactly that. A file is read beneath the data root
//! alone and through no link, and one that cannot be read that way is never remembered.
//!
//! What the finder answers and what the record holds are both taken as somebody else's
//! word. Each time a file is read or removed it has to be a subtitle by its name, and the
//! finder itself has to have the library mounted to be written, by the record of its
//! plugin: nothing is removed for a finder that could not remove it itself.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_contract::capabilities::subtitles::fetch;
use serde::{Deserialize, Serialize};

use super::super::Ctx;
use super::Told;
use super::forgetting::Library;
use crate::instant::{Instant, MINUTE};
use crate::ports::digest::sha256_of;
use crate::ports::filesystem::{Confined, Fault};
use crate::ports::service::CuratorId;
use crate::project::entry::Library as Mounted;
use crate::reconfigure::relocating::below_mount;
use crate::wiring::Filler;

/// The most seconds between two times the finders are asked what they placed.
pub(super) const REMEMBERED_EVERY: u64 = 15 * MINUTE;

/// What a subtitle file a finder fetches ends in: each format Bazarr and Sublarr write one
/// in, which is one file each.
const SUBTITLES: [&str; 4] = ["srt", "ass", "ssa", "vtt"];

/// Why a remembered file is not looked at where the data root cannot be reached.
const UNREACHED: &str = "the data folder cannot be read on this machine";

/// One placing of a subtitle: for which item of which curator, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Placing {
    /// The curator's id.
    curator: String,
    /// The curator's own id for the item.
    item: CuratorId,
    /// When the finder recorded it.
    at: Instant,
}

/// One subtitle a finder placed, as it stood when it was still as the finder placed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Placed {
    /// Its placing.
    placing: Placing,
    /// The SHA-256 of what the file held.
    sha256: String,
}

/// Each subtitle remembered of one finder, by its file as the finder names it.
pub(crate) type Known = BTreeMap<String, Placed>;

/// Ask `finder`, which the service `named` is, what it placed for the items of the curators
/// `told`, and remember in `known` each subtitle not remembered yet, or placed again since.
/// Every file it answered; nothing where it cannot say.
///
/// A file is read after the finder said it is as it placed it and can change in between, so
/// it is remembered only where the finder says so once more after the read.
pub(super) async fn remember(
    ctx: &Ctx,
    (named, finder): (&Filler, &dyn fetch::Fills),
    told: &[Told<'_>],
    known: &mut Known,
) -> Option<BTreeSet<String>> {
    let answered = placings(finder, told).await?;
    let fresh: Vec<String> = answered
        .iter()
        .filter(|(file, placing)| {
            known
                .get(*file)
                .is_none_or(|held| held.placing != **placing)
        })
        .map(|(file, _)| file.clone())
        .collect();
    if !fresh.is_empty() {
        known.retain(|file, _| !fresh.contains(file));
        let read = digests(ctx, named, fresh).await;
        let still = placings(finder, told).await?;
        for (file, sha256) in read {
            let placing = answered
                .get(&file)
                .filter(|placing| still.get(&file) == Some(placing));
            if let Some(placing) = placing.cloned() {
                known.insert(file, Placed { placing, sha256 });
            }
        }
    }
    Some(answered.into_keys().collect())
}

/// Each subtitle `finder` says is still as it placed it for an item of a curator of `told`,
/// by its file: nothing where it cannot say.
async fn placings(
    finder: &dyn fetch::Fills,
    told: &[Told<'_>],
) -> Option<BTreeMap<String, Placing>> {
    let standing = finder.placements().await.ok()?;
    Some(
        standing
            .into_iter()
            .filter_map(|one| {
                let (curator, _, _) = told.iter().find(|(_, which, _)| *which == one.item.which)?;
                let placing = Placing {
                    curator: curator.id.clone(),
                    item: one.item.id,
                    at: one.at,
                };
                Some((one.placement.file, placing))
            })
            .collect(),
    )
}

/// Drop from `known` what is remembered of the curator `curator` and no longer needed once
/// `library` was read: of an item it holds, each file the finder no longer `answered`,
/// where it answered; and of an item it neither holds nor misses, everything.
pub(super) fn pruned(
    known: &mut Known,
    curator: &str,
    library: &Library,
    answered: Option<&BTreeSet<String>>,
) {
    known.retain(|file, one| {
        let item = &one.placing.item;
        one.placing.curator != curator
            || library.missed.contains_key(item)
            || (library.held.contains(item) && answered.is_none_or(|files| files.contains(file)))
    });
}

/// What is remembered in `known` of the item `item` of `curator`, taken out of it.
pub(super) fn taken_out(known: &mut Known, curator: &str, item: &CuratorId) -> Known {
    let (mine, others) = std::mem::take(known)
        .into_iter()
        .partition(|(_, one)| one.placing.curator == curator && one.placing.item == *item);
    *known = others;
    mine
}

/// Make what `known` remembers of the item `gone` of `curator` be of its item `again`.
pub(super) fn handed_over(known: &mut Known, curator: &str, gone: &CuratorId, again: &CuratorId) {
    for (file, mut one) in taken_out(known, curator, gone) {
        one.placing.item = again.clone();
        known.insert(file, one);
    }
}

/// How remembered files were found on this machine's disk.
#[derive(Debug, Default)]
pub(super) struct Seen {
    /// Each still as it was placed.
    pub(super) standing: Known,
    /// How many are not there, each removed by the look itself where it was asked to.
    pub(super) gone: usize,
    /// How many hold something else than what was placed.
    pub(super) changed: usize,
    /// Each that could not be read or removed, with why.
    pub(super) failed: BTreeMap<String, (Placed, String)>,
}

/// How one remembered file was found.
enum Fate {
    /// Not there.
    Gone,
    /// Holding something else than what was placed.
    Changed,
    /// As it was placed.
    Standing,
}

/// How the files `known` of the finder `named` stand now, each that is as it was placed
/// removed where `removing`. One that is no subtitle is passed over, and nothing is
/// looked at for a finder that may not write the library.
pub(super) async fn seen(ctx: &Ctx, named: &Filler, known: Known, removing: bool) -> Seen {
    if known.is_empty() || !writes(ctx, named) {
        return Seen::default();
    }
    let looked = known.clone();
    on_disk(ctx, move |confined, root| {
        let mut seen = Seen::default();
        for (file, one) in looked {
            let Some(at) = subtitle(root, &file) else {
                continue;
            };
            let fate = digest(confined, root, &at).and_then(|held| match held {
                None => Ok(Fate::Gone),
                Some(now) if now != one.sha256 => Ok(Fate::Changed),
                Some(_) if removing => confined.removed(&at, root).map(|()| Fate::Gone),
                Some(_) => Ok(Fate::Standing),
            });
            match fate {
                Ok(Fate::Gone) => seen.gone += 1,
                Ok(Fate::Changed) => seen.changed += 1,
                Ok(Fate::Standing) => {
                    seen.standing.insert(file, one);
                }
                Err(fault) => {
                    seen.failed.insert(file, (one, fault.message));
                }
            }
        }
        seen
    })
    .await
    .unwrap_or_else(|| Seen {
        failed: known
            .into_iter()
            .map(|(file, one)| (file, (one, UNREACHED.to_owned())))
            .collect(),
        ..Seen::default()
    })
}

/// Whether the finder `named` has the library mounted to be written, by what its plugin was
/// recorded placing: the finder's own service, which writes the subtitles, and not the
/// adapter in front of it, which only reports them.
fn writes(ctx: &Ctx, named: &Filler) -> bool {
    let register = crate::app::plugins::read_or_empty(ctx);
    let plugin = named.brought_by().and_then(|plugin| register.holds(plugin));
    plugin
        .and_then(|plugin| plugin.services.iter().find(|one| one.service == named.id))
        .is_some_and(|one| Mounted::declared(one.takes_data, one.fields.data_ro) == Mounted::Taken)
}

/// Where the subtitle `file`, as a finder names it, lies beneath the data root `root`:
/// nothing where it lies elsewhere or its name is not a subtitle's.
fn subtitle(root: &Path, file: &str) -> Option<PathBuf> {
    let within = below_mount(file)?;
    let ending = within.extension()?.to_str()?;
    SUBTITLES
        .iter()
        .any(|one| ending.eq_ignore_ascii_case(one))
        .then(|| root.join(within))
}

/// The digest of each of `files` of the finder `named` that can be read.
async fn digests(ctx: &Ctx, named: &Filler, files: Vec<String>) -> Vec<(String, String)> {
    if !writes(ctx, named) {
        return Vec::new();
    }
    on_disk(ctx, move |confined, root| {
        files
            .into_iter()
            .filter_map(|file| {
                let sha256 = digest(confined, root, &subtitle(root, &file)?).ok()??;
                Some((file, sha256))
            })
            .collect()
    })
    .await
    .unwrap_or_default()
}

/// What `work` answers of the disk and the data root on this machine, on a thread that may
/// block: nothing where the data root is not there.
async fn on_disk<T: Send + 'static>(
    ctx: &Ctx,
    work: impl FnOnce(&dyn Confined, &Path) -> T + Send + 'static,
) -> Option<T> {
    let root = crate::app::targets::data_root(ctx)?;
    let root = ctx.seams.filesystem.canonicalize(&root).await.ok()?;
    let confined = Arc::clone(&ctx.seams.confined);
    tokio::task::spawn_blocking(move || work(confined.as_ref(), &root))
        .await
        .ok()
}

/// The digest of what the file `at` beneath `root` holds: nothing where it is not there.
fn digest(confined: &dyn Confined, root: &Path, at: &Path) -> Result<Option<String>, Fault> {
    let held = confined.bytes(at, root)?;
    Ok(held.map(|bytes| sha256_of(&bytes)))
}

#[cfg(test)]
mod tests;
