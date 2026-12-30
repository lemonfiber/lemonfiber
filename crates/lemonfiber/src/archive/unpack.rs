//! Reading an archive back onto disk, safely.
//!
//! Everything about *taking apart* what a capture wrote: where a member is
//! allowed to land, what a leftover staging looks like, how much room a tree
//! needs. Kept apart from the packing side so the rules a hostile archive is held
//! to read as one piece rather than as asides in the middle of writing one.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use flate2::read::GzDecoder;
use lemonfiber_core::archive::{Fault, Found};

use lemonfiber_core::copying::Meter;
use lemonfiber_platform::beneath::{drawn, Kind, Source, Tree, Unpacking};
use lemonfiber_platform::fs::{reading, OWNER_DIRECTORY};

use super::{Metered, MANIFEST, STAGED, STAGING};

/// One area of a restore: what the archive names it, where it goes, and its unpacking once an
/// entry of it is met.
pub(super) struct Area<'a> {
    /// The path its entries begin with.
    name: &'a str,
    /// The directory it is restored to.
    target: &'a Path,
    /// Its unpacking.
    unpacking: Option<Unpacking>,
}

impl<'a> Area<'a> {
    /// The area `name`, restored to `target`, with nothing of it unpacked.
    pub(super) const fn of(name: &'a str, target: &'a Path) -> Self {
        Self {
            name,
            target,
            unpacking: None,
        }
    }

    /// Take away what a restore of this area that stopped part-way staged.
    pub(super) fn swept(&self) {
        let _ = Unpacking::swept(self.target, STAGED);
    }

    /// Where it goes, and its unpacking, where an entry of it was met.
    pub(super) fn begun(&self) -> Option<(&Path, &Unpacking)> {
        self.unpacking.as_ref().map(|held| (self.target, held))
    }

    /// Its unpacking, begun where it was not.
    fn begin(&mut self) -> Result<&Unpacking, Fault> {
        let held = match self.unpacking.take() {
            Some(held) => held,
            None => Unpacking::begin(self.target, STAGED).map_err(unwritten(self.target))?,
        };
        Ok(self.unpacking.insert(held))
    }
}

/// Unpack every entry into its area's staging directory, refusing any that would
/// escape its area or that is not a plain file or directory.
pub(super) fn stage(src: &Path, areas: &mut [Area<'_>], meter: &dyn Meter) -> Result<(), Fault> {
    let file = reading(src).map_err(fault)?;
    let mut archive = tar::Archive::new(Metered {
        inner: GzDecoder::new(file),
        meter,
    });
    for entry in archive.entries().map_err(fault)? {
        let mut entry = entry.map_err(fault)?;
        let path = entry.path().map_err(fault)?.into_owned();
        if path == Path::new(MANIFEST) {
            continue;
        }
        if !contained(&path) {
            return Err(Fault::refused(
                &path,
                format!(
                    "the archive entry {} would be written outside its area",
                    path.display()
                ),
            ));
        }
        // Drop any leading `./` the archive used, so an entry named `./config/.env`
        // is placed under `config` rather than silently skipped for not beginning
        // with a plain name — the completeness hazard of a partial restore that
        // reports success.
        let normalized: PathBuf = path
            .components()
            .filter(|component| !matches!(component, Component::CurDir))
            .collect();
        let mut components = normalized.components();
        let Some(Component::Normal(_)) = components.next() else {
            // Nothing but `.`: the archive's own root marker, not a member.
            continue;
        };
        let rest: PathBuf = components.collect();
        if in_another(areas, &normalized, &rest) {
            return Err(Fault::refused(
                &normalized,
                format!(
                    "the archive entry {} would be written where another area is restored",
                    normalized.display()
                ),
            ));
        }
        let Some(area) = areas
            .iter_mut()
            .find(|area| normalized.starts_with(area.name))
        else {
            return Err(Fault::refused(
                &normalized,
                format!(
                    "the archive entry {} lies outside every area this restore writes",
                    normalized.display()
                ),
            ));
        };
        match entry.header().entry_type() {
            tar::EntryType::Regular | tar::EntryType::Directory => {}
            other => {
                return Err(Fault::refused(
                    &normalized,
                    format!(
                        "the archive entry {} is a {other:?}, not a file or directory",
                        normalized.display()
                    ),
                ))
            }
        }

        meter.writing(&normalized.to_string_lossy());
        let into = area.begin()?;
        let out = into.at().join(&rest);
        let names: Vec<&OsStr> = rest.iter().collect();
        if entry.header().entry_type() == tar::EntryType::Directory {
            into.directory(&names).map_err(unwritten(&out))?;
        } else {
            put(&mut entry, into, &names).map_err(unpacking)?;
        }
    }
    std::io::copy(&mut archive.into_inner(), &mut std::io::sink()).map_err(fault)?;
    Ok(())
}

/// Whether an entry the archive names `normalized`, `rest` beneath its area, would land where
/// another of `areas` is restored.
fn in_another(areas: &[Area<'_>], normalized: &Path, rest: &Path) -> bool {
    areas
        .iter()
        .find(|area| normalized.starts_with(area.name))
        .is_some_and(|area| {
            let lands = area.target.join(rest);
            areas.iter().any(|other| {
                other.target != area.target
                    && other.target.starts_with(area.target)
                    && lands.starts_with(other.target)
            })
        })
}

/// `entry` written as the file `names` lead to in the staging directory of `into`, made new,
/// with the time it was last changed where the machine can hold it.
///
/// Its owner's bits alone are kept of the mode the archive says, so nothing lands readable
/// or writable by anybody else whatever the archive claimed: `config/.env` carries the VPN
/// key and provider passwords.
///
/// # Errors
///
/// Where the archive cannot be read, the entry names its area itself, or the platform refuses.
pub(super) fn put(
    entry: &mut tar::Entry<'_, impl std::io::Read>,
    into: &Unpacking,
    names: &[&OsStr],
) -> std::io::Result<()> {
    let mode = entry.header().mode()? & OWNER_DIRECTORY;
    let changed = Duration::from_secs(entry.header().mtime()?);
    let (last, above) = names.split_last().ok_or(std::io::ErrorKind::InvalidData)?;
    let mut file = into.file(above, last, mode)?;
    std::io::copy(entry, &mut file)?;
    UNIX_EPOCH
        .checked_add(changed)
        .map_or(Ok(()), |at| file.set_modified(at))
}

/// Whether an archive-relative path stays within the tree it unpacks into: a
/// non-empty path of ordinary names, no `..`, no root, no drive prefix.
pub(super) fn contained(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_) | Component::CurDir))
}

/// Each directory in `source` a restore of it that stopped part-way staged into.
pub(super) fn stagings(source: &Path) -> Vec<PathBuf> {
    let Ok(Source::Directory(tree)) = Source::at(source) else {
        return Vec::new();
    };
    let entries = tree.entries().into_iter().flatten();
    entries
        .filter(|inside| drawn(&inside.name, STAGED))
        .map(|inside| source.join(inside.name))
        .collect()
}

/// A process-unique temporary name for an archive being written, beside its
/// destination so the rename that places it stays on one filesystem, and carrying
/// the process id so two concurrent captures never write the same temporary.
pub(super) fn write_staging(dest: &Path) -> PathBuf {
    let name = dest.file_name().map_or_else(
        || "backup".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    dest.with_file_name(format!("{name}.{}.{STAGING}", std::process::id()))
}

/// Turn any error carrying a message into an archive [`Fault`].
pub(super) fn fault(error: impl std::fmt::Display) -> Fault {
    Fault::new(error.to_string())
}

/// What turns an error writing `path` on this machine into a [`Fault`] naming it.
pub(super) fn unwritten(path: &Path) -> impl Fn(std::io::Error) -> Fault + '_ {
    move |error| Fault::new(format!("{}: {error}", path.display())).while_writing()
}

/// A fault unpacking one entry: raised reading the archive where its kind is one a
/// stream that cannot be read gives, and raised writing on this machine otherwise.
fn unpacking(error: std::io::Error) -> Fault {
    use std::io::ErrorKind::{InvalidData, InvalidInput, Other, UnexpectedEof};
    let read = matches!(
        error.kind(),
        InvalidData | InvalidInput | Other | UnexpectedEof
    );
    if read {
        fault(error)
    } else {
        fault(error).while_writing()
    }
}

/// The name a commit moves the child `name` of a target to while it puts the new one in its
/// place.
pub(super) fn aside_of(name: &OsStr) -> OsString {
    let mut aside = name.to_owned();
    aside.push(".replaced");
    aside
}

/// Refuse to commit `areas` where a child one would replace has an aside a stopped restore
/// left, which may be the only copy of what that child held.
pub(super) fn left_aside(areas: &[Area<'_>]) -> Result<(), Fault> {
    for (target, unpacking) in areas.iter().filter_map(Area::begun) {
        for child in unpacking.staged().map_err(unwritten(unpacking.at()))? {
            let name = aside_of(&child);
            if unpacking.stands(&name) {
                let aside = target.join(name);
                return Err(Fault::left(
                    &aside,
                    format!(
                        "{} was left by a restore that stopped part-way, and may be the only \
                         copy of what it held",
                        aside.display()
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// Refuse an archive that staged no file at all.
pub(super) fn something(areas: &[Area<'_>]) -> Result<(), Fault> {
    for (_, unpacking) in areas.iter().filter_map(Area::begun) {
        if unpacking
            .holds_a_file()
            .map_err(unwritten(unpacking.at()))?
        {
            return Ok(());
        }
    }
    Err(Fault::new("the archive holds no file to restore"))
}

/// What `source` holds: a file where it is one, or where it is a directory with one anywhere
/// beneath it, apart from what `left_out` names. A link is followed for `source` itself, as far
/// as [`Source::at`] follows one, and for nothing beneath it.
///
/// An error where that could not be settled: something could not be read, a link leads
/// nowhere or where it is not followed, or nothing but links was found.
pub(super) fn holds(source: &Path, left_out: &[PathBuf]) -> std::io::Result<Found> {
    match Source::at(source) {
        Ok(Source::Directory(tree)) => holds_beneath(&tree, left_out),
        Ok(Source::File(_)) => Ok(Found::Held),
        Ok(Source::Other) => Ok(Found::Empty),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let standing = source
                .ancestors()
                .find(|path| path.symlink_metadata().is_ok());
            standing.map_or(Ok(()), |path| path.metadata().map(|_| ()))?;
            Ok(Found::Absent)
        }
        Err(error) => Err(shut(source, &error)),
    }
}

/// `error`, met opening `dir`, naming it and whose it is.
fn shut(dir: &Path, error: &std::io::Error) -> std::io::Error {
    let whose = fs::metadata(dir)
        .ok()
        .and_then(|meta| lemonfiber_platform::fs::owned(&meta))
        .map(|owned| {
            format!(
                ", owned by user {} and group {} with mode {:o}",
                owned.uid,
                owned.gid,
                owned.mode & 0o7777
            )
        })
        .unwrap_or_default();
    std::io::Error::new(error.kind(), format!("{}{whose}: {error}", dir.display()))
}

/// Whether a file lies anywhere beneath `tree`, apart from what `left_out` names. An error
/// where only a link does.
fn holds_beneath(tree: &Tree, left_out: &[PathBuf]) -> std::io::Result<Found> {
    let mut linked = None;
    for inside in tree.entries().map_err(|error| shut(tree.at(), &error))? {
        let at = tree.at().join(&inside.name);
        if left_out.contains(&at) {
            continue;
        }
        let held = match inside.kind {
            Kind::File => true,
            Kind::Directory => {
                let beneath = tree
                    .directory(&inside.name)
                    .map_err(|error| shut(&at, &error))?;
                holds_beneath(&beneath, left_out)? == Found::Held
            }
            Kind::Link => {
                linked = Some(at);
                false
            }
            Kind::Other => false,
        };
        if held {
            return Ok(Found::Held);
        }
    }
    linked.map_or(Ok(Found::Empty), |link| {
        Err(std::io::Error::other(format!(
            "{} is a link, and a backup follows none",
            link.display()
        )))
    })
}

/// The total size of everything in `tree`, apart from what `left_out` names.
///
/// A best-effort estimate for the space check: an entry that cannot be read
/// contributes nothing rather than aborting the measurement, since the headroom
/// the caller keeps absorbs an estimate that is a little low.
pub(super) fn sized(tree: &Tree, left_out: &[PathBuf]) -> u64 {
    let entries = tree.entries().into_iter().flatten();
    entries
        .filter(|inside| !left_out.contains(&tree.at().join(&inside.name)))
        .map(|inside| match inside.kind {
            Kind::File => inside.bytes,
            Kind::Directory => tree
                .directory(&inside.name)
                .map_or(0, |beneath| sized(&beneath, left_out)),
            Kind::Link | Kind::Other => 0,
        })
        .sum()
}

/// The nearest ancestor of `path` that exists, so free space can be read for a
/// backups directory that has not been created yet.
pub(super) fn nearest_existing(path: &Path) -> &Path {
    path.ancestors()
        .find(|ancestor| ancestor.exists())
        .unwrap_or(path)
}

/// Bytes free on the volume `dir` sits on, by the longest mount point that
/// contains it — the same longest-prefix rule the storage check attributes a path
/// to a mount with.
pub(super) fn free_bytes(dir: &Path) -> u64 {
    let probe = nearest_existing(dir).to_path_buf();
    let disks: Vec<sysinfo::Disk> = sysinfo::Disks::new_with_refreshed_list()
        .map(Vec::from)
        .unwrap_or_default();
    disks
        .iter()
        .filter(|disk| probe.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().components().count())
        .map_or(0, sysinfo::Disk::available_space)
}
