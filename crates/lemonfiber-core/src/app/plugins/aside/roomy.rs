//! Whether there is room to put one version of a plugin on in place of another, asked before
//! anything stops: for the files that come along out of volumes nobody named, for the copy of
//! what the one keeps, and for unpacking a copy beside what is there when it is put back.

use std::path::{Path, PathBuf};

use crate::app::Ctx;
use crate::archive::Fault;
use crate::backup::run::HEADROOM;
use crate::bytes::humanize;
use crate::error::codes::update::BACKUP_NOT_MADE;
use crate::error::{Problem, Remedy};
use crate::plugin::{Installed, told_apart};

use super::{Aside, Said, copied_of, root, state};

/// See that there is room to put `to` on in place of `was`, copying what each service named
/// in `over` holds too, and putting back what `returning` holds, where that is an undo.
///
/// # Errors
///
/// Where there is not, saying how much is needed and how much is free, or either could not be
/// measured.
pub(in crate::app::plugins) async fn roomy(
    ctx: &Ctx,
    versions: (&Installed, &Installed),
    (stack, over): (&Path, &[String]),
    returning: Option<&Aside>,
) -> Result<(), Box<Problem>> {
    let said = Said::of([versions.0, versions.1], stack);
    let mut items = Vec::new();
    for placed in copied_of(versions, over) {
        items.extend(state::items(ctx, stack, (placed, &said))?);
    }
    let coming = super::super::bringing_along::coming(ctx, versions, stack).await?;
    if items.is_empty() && coming.is_empty() {
        return Ok(());
    }
    let (Some(archives), Some(kept)) = (ctx.archives.as_ref(), root(ctx)) else {
        return Err(refused(
            versions,
            "What it keeps has to be copied first, and this machine has no place for that copy",
            "Run lemonfiber setup, then ask for the same again".to_owned(),
        ));
    };
    let unread = |why: Fault| {
        refused(
            versions,
            &format!("The free space could not be read: {}", why.message),
            "Ask for the same again; if it stays, run lemonfiber doctor".to_owned(),
        )
    };
    let copy = archives.vault.space(&kept, &items).await.map_err(unread)?;
    let unpacked = returning.map_or(copy.needed, |aside| {
        aside.bytes.values().copied().fold(0, u64::saturating_add)
    });
    let mut wants = vec![(kept, copy.needed), (stack.to_path_buf(), unpacked)];
    wants.extend(coming);
    let mut disks: Vec<Disk> = Vec::new();
    for (at, bytes) in wants {
        let number = disk(&at);
        match disks.iter_mut().find(|one| is_one(one.number, number)) {
            Some(one) => one.needed = one.needed.saturating_add(bytes),
            None => disks.push(Disk {
                number,
                at,
                needed: bytes,
            }),
        }
    }
    for one in disks {
        let space = archives.vault.space(&one.at, &[]).await.map_err(unread)?;
        let whole = one.needed.saturating_add(HEADROOM);
        if space.available < whole {
            return Err(refused(
                versions,
                &format!(
                    "Its files that lie in a Docker volume without a name come along, what it keeps \
                     is copied first, and a copy is unpacked beside it where it is put back: \
                     together that takes {} on the disk {} is on, and that has {} free",
                    humanize(whole),
                    one.at.display(),
                    humanize(space.available)
                ),
                format!(
                    "Free {} on that disk, then ask for the same again",
                    humanize(whole.saturating_sub(space.available))
                ),
            ));
        }
    }
    Ok(())
}

/// A disk, and what is to be written on it.
struct Disk {
    /// Which it is, where that is known.
    number: Option<u64>,
    /// A directory on it.
    at: PathBuf,
    /// How many bytes are written there.
    needed: u64,
}

/// The disk `at` is on, or is on once it is made.
fn disk(at: &Path) -> Option<u64> {
    at.ancestors().find_map(|at| {
        let meta = std::fs::metadata(at).ok()?;
        lemonfiber_platform::fs::volume(at, &meta)
    })
}

/// Whether `one` and `other` are one disk, which is what is assumed where either is not known.
fn is_one(one: Option<u64>, other: Option<u64>) -> bool {
    one.zip(other).is_none_or(|(one, other)| one == other)
}

/// The refusal of putting the one version on in place of the other for `why`, with nothing
/// touched.
fn refused((was, to): (&Installed, &Installed), why: &str, remedy: String) -> Box<Problem> {
    let (from, onto) = told_apart(was, to);
    Box::new(Problem::new(
        BACKUP_NOT_MADE,
        format!("{} was not moved from {from} to {onto}", was.plugin),
        format!("{why}. Nothing was stopped and nothing was changed."),
        Remedy::new(remedy),
    ))
}

#[cfg(test)]
mod tests;
