//! What the engine's archive of a service's directories holds, and the archive a copy keeps
//! made from it.
//!
//! The engine names a directory by its place in the list it was asked for in. A copy names it
//! as its caller does, holds plain files and directories with the owner, group and mode each
//! had, and leaves out anything else, by name. A file with more than one name comes once and
//! is then named again: a copy holds its content under each name.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Seek as _, Write, copy};
use std::path::{Component, Path, PathBuf};

use tar::EntryType;

use crate::copying::Meter;
use crate::ports::docker::TREES;

/// The set-user and set-group bits of a mode.
pub(super) const RAISED: u32 = 0o6000;

/// One file or directory of a copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The path the copy holds it under.
    pub name: PathBuf,
    /// The bytes of a file, or nothing for a directory.
    pub size: Option<u64>,
    /// The user it belongs to, by number.
    pub user: u64,
    /// The group it belongs to, by number.
    pub group: u64,
    /// Its mode, with every bit it has.
    pub mode: u32,
}

impl Entry {
    /// Whether it is a file with a set-user or set-group bit, which no restore puts back.
    #[must_use]
    pub const fn is_raised(&self) -> bool {
        self.size.is_some() && self.mode & RAISED != 0
    }
}

/// What a copy of a service's directories comes to.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Taken {
    /// Every file and directory, in the order the engine gave them.
    pub entries: Vec<Entry>,
    /// Each link, socket and other entry that is neither, and so is in no copy.
    pub apart: Vec<PathBuf>,
}

impl Taken {
    /// The bytes of every file, one with more than one name counted under each.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.entries
            .iter()
            .filter_map(|entry| entry.size)
            .fold(0, u64::saturating_add)
    }
}

/// What an archive was found to hold before it is copied.
#[derive(Debug, Default)]
pub struct Measured {
    /// What a copy of it comes to.
    pub taken: Taken,
    /// Each file named again later on, as the engine names it.
    again: BTreeSet<PathBuf>,
}

/// Read what a copy takes of the engine's archive `from` of `trees`, each by what a copy calls
/// it, copying nothing.
///
/// # Errors
///
/// Where it cannot be read, or holds an entry outside `trees` or a second name for a file it
/// does not hold, and where it does not hold one of `trees` itself: that is no empty directory.
pub fn measured(from: &mut dyn Read, trees: &[PathBuf]) -> Result<Measured> {
    let mut sizes = BTreeMap::new();
    let mut measured = Measured::default();
    for entry in tar::Archive::new(from).entries()? {
        let entry = entry?;
        let Some(met) = Met::of(&entry, trees)? else {
            continue;
        };
        let size = match &met.kind {
            Kind::Directory => None,
            Kind::Apart => {
                measured.taken.apart.push(met.name);
                continue;
            }
            Kind::File => {
                sizes.insert(met.engines.clone(), entry.size());
                Some(entry.size())
            }
            Kind::Again(first) => {
                let size = sizes.get(first).copied().ok_or_else(|| unknown(first))?;
                measured.again.insert(first.clone());
                Some(size)
            }
        };
        let entry = met.entry(entry.header(), size)?;
        measured.taken.entries.push(entry);
    }
    let has = |tree: &&PathBuf| {
        let mut entries = measured.taken.entries.iter();
        entries.any(|entry| entry.name == **tree)
    };
    match trees.iter().find(|tree| !has(tree)) {
        Some(missing) => Err(absent(missing)),
        None => Ok(measured),
    }
}

/// Whether the engine's archive `from` of `trees` holds anything beneath them, or any file
/// where `files` are asked for: no more of it is read than says so.
///
/// # Errors
///
/// As [`measured`].
pub fn holds(from: &mut dyn Read, trees: &[PathBuf], files: bool) -> Result<bool> {
    let mut met_any = false;
    for entry in tar::Archive::new(from).entries()? {
        let entry = entry?;
        let Some(met) = Met::of(&entry, trees)? else {
            continue;
        };
        met_any = true;
        let is_file = matches!(met.kind, Kind::File | Kind::Again(_));
        if is_file || !(files || trees.contains(&met.name)) {
            return Ok(true);
        }
    }
    let first = trees.first().filter(|_| !met_any);
    first.map_or(Ok(false), |missing| Err(absent(missing)))
}

/// Copy what the engine's archive `from` of `trees` holds into `into`, as `measured` found it.
/// The content of a file that is named again waits in `spool`, a directory of the caller's.
///
/// # Errors
///
/// Where it cannot be read or written, or no longer holds what was measured.
pub fn copied<W: Write>(
    from: &mut dyn Read,
    trees: &[PathBuf],
    measured: &Measured,
    spool: &Path,
    into: &mut tar::Builder<W>,
    meter: &dyn Meter,
) -> Result<()> {
    let mut waiting: BTreeMap<PathBuf, File> = BTreeMap::new();
    let mut expected = measured.taken.entries.iter();
    for entry in tar::Archive::new(from).entries()? {
        let mut entry = entry?;
        let Some(met) = Met::of(&entry, trees)? else {
            continue;
        };
        if met.kind == Kind::Apart {
            continue;
        }
        if measured.again.contains(&met.engines) {
            let mut kept = spooled(spool, waiting.len())?;
            copy(&mut entry, &mut kept)?;
            waiting.insert(met.engines.clone(), kept);
        }
        let first = match &met.kind {
            Kind::Again(first) => first,
            _ => &met.engines,
        };
        let size = match waiting.get(first) {
            Some(kept) => Some(kept.metadata()?.len()),
            None => (met.kind == Kind::File).then_some(entry.size()),
        };
        let header = entry.header().clone();
        let found = met.entry(&header, size)?;
        if expected.next() != Some(&found) {
            return Err(moved(&found.name));
        }
        if let Some(mut kept) = waiting.get(first) {
            kept.rewind()?;
            let mut kept = Metered { inner: kept, meter };
            written(into, &found, &header, &mut kept, meter)?;
        } else {
            let mut read = Metered {
                inner: entry,
                meter,
            };
            written(into, &found, &header, &mut read, meter)?;
        }
    }
    match expected.next() {
        Some(gone) => Err(moved(&gone.name)),
        None => Ok(()),
    }
}

/// Append `entry` to `into` with its bytes from `body`, changed last when `header` says.
fn written<W: Write>(
    into: &mut tar::Builder<W>,
    entry: &Entry,
    header: &tar::Header,
    body: &mut dyn Read,
    meter: &dyn Meter,
) -> Result<()> {
    meter.writing(&entry.name.to_string_lossy());
    let mut kept = tar::Header::new_gnu();
    kept.set_entry_type(
        entry
            .size
            .map_or(EntryType::Directory, |_| EntryType::Regular),
    );
    kept.set_size(entry.size.unwrap_or_default());
    kept.set_uid(entry.user);
    kept.set_gid(entry.group);
    kept.set_mode(entry.mode);
    kept.set_mtime(header.mtime()?);
    into.append_data(&mut kept, &entry.name, body)
}

/// A new file in `spool` for the content of a file that is named again, readable by its owner
/// alone. It goes with `spool`.
fn spooled(spool: &Path, place: usize) -> Result<File> {
    lemonfiber_platform::fs::owner_only(
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true),
    )
    .open(spool.join(place.to_string()))
}

/// What an entry of the engine's is to a copy.
#[derive(Debug, PartialEq, Eq)]
enum Kind {
    /// A file, with its content.
    File,
    /// Another name of the file the engine called this earlier on.
    Again(PathBuf),
    /// A directory.
    Directory,
    /// Anything no copy holds.
    Apart,
}

/// One entry of the engine's archive, as it was met.
#[derive(Debug)]
struct Met {
    /// What the engine calls it.
    engines: PathBuf,
    /// What a copy calls it.
    name: PathBuf,
    kind: Kind,
}

impl Met {
    /// What `entry` is, or nothing for the directory all of `trees` lie in.
    fn of<R: Read>(entry: &tar::Entry<'_, R>, trees: &[PathBuf]) -> Result<Option<Self>> {
        let engines = plain(&entry.path()?)?;
        let mut parts = engines.components().skip(1);
        let Some(place) = parts.next() else {
            return Ok(None);
        };
        let tree = place
            .as_os_str()
            .to_str()
            .and_then(|place| place.parse::<usize>().ok())
            .and_then(|place| trees.get(place))
            .ok_or_else(|| outside(&engines))?;
        let rest: PathBuf = parts.collect();
        let kind = match entry.header().entry_type() {
            EntryType::Regular | EntryType::Continuous | EntryType::GNUSparse => Kind::File,
            EntryType::Directory => Kind::Directory,
            EntryType::Link => {
                let first = entry.link_name()?.unwrap_or_default();
                Kind::Again(plain(&first)?)
            }
            _ => Kind::Apart,
        };
        let name = if rest.as_os_str().is_empty() {
            tree.clone()
        } else {
            tree.join(rest)
        };
        Ok(Some(Self {
            engines,
            name,
            kind,
        }))
    }

    /// The entry of a copy this is, with the owner, group and mode `header` gives.
    fn entry(&self, header: &tar::Header, size: Option<u64>) -> Result<Entry> {
        Ok(Entry {
            name: self.name.clone(),
            size,
            user: header.uid()?,
            group: header.gid()?,
            mode: header.mode()? & 0o7777,
        })
    }
}

/// `path` as plain names beneath the directory every tree lies in, and refused otherwise.
fn plain(path: &Path) -> Result<PathBuf> {
    let mut plain = PathBuf::new();
    for part in path.components() {
        if matches!(part, Component::ParentDir | Component::Prefix(_)) {
            return Err(outside(path));
        }
        if let Component::Normal(name) = part {
            plain.push(name);
        }
    }
    if plain.starts_with(TREES) {
        return Ok(plain);
    }
    Err(outside(path))
}

/// A reader whose bytes are told to a [`Meter`] as they are read.
pub(super) struct Metered<'meter, R> {
    pub(super) inner: R,
    pub(super) meter: &'meter dyn Meter,
}

impl<R: Read> Read for Metered<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let read = self.inner.read(buf)?;
        self.meter.wrote(u64::try_from(read).unwrap_or(u64::MAX));
        Ok(read)
    }
}

/// The refusal of an entry that lies in none of the directories asked for.
fn outside(path: &Path) -> Error {
    Error::new(
        ErrorKind::InvalidData,
        format!(
            "the engine handed over {}, which was not asked for",
            path.display()
        ),
    )
}

/// The refusal of an archive that does not hold `tree`, which was asked for.
fn absent(tree: &Path) -> Error {
    Error::new(
        ErrorKind::InvalidData,
        format!("the engine handed over nothing of {}", tree.display()),
    )
}

/// The refusal of a second name for a file the archive did not hold before it.
fn unknown(first: &Path) -> Error {
    Error::new(
        ErrorKind::InvalidData,
        format!(
            "the engine named {} again without its content",
            first.display()
        ),
    )
}

/// The refusal of a copy whose files are not the ones that were measured.
fn moved(name: &Path) -> Error {
    Error::other(format!("{} changed while it was copied", name.display()))
}

#[cfg(test)]
mod tests;
