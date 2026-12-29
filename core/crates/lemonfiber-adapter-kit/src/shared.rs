//! A file in the configuration directory an adapter shares with the upstream it fronts,
//! written and read without following a link.
//!
//! The upstream can write that directory too, so any name in it may be a link it planted
//! to send a write elsewhere. The directory is opened once, refusing a link there, and
//! every step after it works on that handle: a stale staging name is unlinked, which
//! removes a link and never follows it; the staging file is created new, refusing to
//! follow one; its mode is set and it is flushed through its own handle; and it is
//! renamed over the target, which replaces a link rather than writing through it; no
//! file is ever opened in place to be written. A read refuses anything but a plain file
//! with one name before opening it, opens it without following a link and without
//! blocking, refuses it again through the handle before reading a byte, and is bounded.
//! A name is a [`SharedName`], one path component, built only by validating it. A file
//! the upstream keeps in a directory of its own beneath the shared one is reached by
//! naming each directory on the way, and each is opened through the handle of the one
//! above it, refusing a link there. A directory is listed through its handle too: only
//! the names of plain files with one name are given, or asked for the directories in it,
//! only those of directories, each looked at without following a link, so a link is
//! never among them, and the list is bounded. When a file was last written is looked at the same way,
//! refusing anything but a plain file with one name.

use std::io::{Read as _, Write as _};
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

use rustix::fs::{
    fchmod, fstat, fsync, openat, renameat, statat, unlinkat, AtFlags, Dir, FileType, Mode, OFlags,
    Stat, CWD,
};
use rustix::io::Errno;

/// The largest file read, so a file the upstream grew without bound is refused rather
/// than held.
pub const LARGEST: u64 = 4 * 1024 * 1024;

/// The bits of a mode a shared file is written with: the owner's write and everyone's
/// read.
const KEPT: u32 = 0o644;

/// The longest file name, in bytes, one path component holds.
const LONGEST_NAME: usize = 255;

/// The most names a directory is listed with, so a directory the upstream filled
/// without bound is refused rather than held.
pub const MOST_NAMES: usize = 100_000;

/// What a staging file is named beside its target: hidden, and never a target's name.
const STAGING: &str = ".writing";

/// Why a shared file was not written or read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unshared {
    /// The name is not one path component.
    Named(String),
    /// The directory, or the file named, is a link or not what was asked for: a
    /// directory that is not one, a file that is not a plain file, or a file that has
    /// another name too.
    Linked(String),
    /// The file is larger than [`LARGEST`].
    Large(String),
    /// The system refused a step, naming the file and why.
    Failed(String, String),
}

impl std::fmt::Display for Unshared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Named(name) => write!(f, "{name:?} is not one plain file name"),
            Self::Linked(name) => write!(f, "{name} is a link or not a plain file"),
            Self::Large(name) => write!(f, "{name} is larger than {LARGEST} bytes"),
            Self::Failed(name, why) => write!(f, "{name} could not be reached: {why}"),
        }
    }
}

impl std::error::Error for Unshared {}

/// One file name in the shared directory: exactly one path component, and never a
/// staging name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedName(String);

impl SharedName {
    /// `name`, where it is one path component: not empty and no longer than a file
    /// name is, not `.` or `..`, with no `/` and no NUL, and not ending as a staging
    /// name does.
    ///
    /// # Errors
    ///
    /// [`Unshared::Named`] for anything else.
    pub fn new(name: &str) -> Result<Self, Unshared> {
        let one = !name.is_empty()
            && name.len() <= LONGEST_NAME
            && name != "."
            && name != ".."
            && !name.contains(['/', '\0'])
            && !name.ends_with(STAGING);
        if one {
            Ok(Self(name.to_owned()))
        } else {
            Err(Unshared::Named(name.to_owned()))
        }
    }

    /// The name as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The configuration directory an adapter shares with its upstream, or a directory
/// beneath it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shared {
    directory: PathBuf,
    beneath: Vec<SharedName>,
}

impl Shared {
    /// The directory shared at `directory`.
    #[must_use]
    pub fn at(directory: &Path) -> Self {
        Self {
            directory: directory.to_path_buf(),
            beneath: Vec::new(),
        }
    }

    /// The directory `name` within this one.
    #[must_use]
    pub fn beneath(&self, name: SharedName) -> Self {
        let mut deeper = self.clone();
        deeper.beneath.push(name);
        deeper
    }

    /// Write `contents` as the whole of the file `name` with `mode`, of which only the
    /// owner's write and everyone's read are kept, replacing whatever stood at the name
    /// and following no link.
    ///
    /// # Errors
    ///
    /// [`Unshared`] where the directory, or one on the way to it, is a link or is not
    /// there, or a step fails; nothing outside the directory is written.
    pub async fn write(
        &self,
        name: &SharedName,
        contents: Vec<u8>,
        mode: u32,
    ) -> Result<(), Unshared> {
        let (directory, beneath) = (self.directory.clone(), self.beneath.clone());
        let owned = name.clone();
        tokio::task::spawn_blocking(move || {
            written(&directory, &beneath, owned.as_str(), &contents, mode)
        })
        .await
        .map_err(failed(name.as_str()))?
    }

    /// What the file `name` holds, or none where nothing is there, or no directory on
    /// the way to it beneath the shared one, following no link.
    ///
    /// # Errors
    ///
    /// [`Unshared`] where a directory on the way or the file is a link, the file is not a
    /// plain file with one name, it is larger than [`LARGEST`], or a step fails.
    pub async fn read(&self, name: &SharedName) -> Result<Option<Vec<u8>>, Unshared> {
        let (directory, beneath) = (self.directory.clone(), self.beneath.clone());
        let owned = name.clone();
        tokio::task::spawn_blocking(move || read(&directory, &beneath, owned.as_str()))
            .await
            .map_err(failed(name.as_str()))?
    }

    /// Remove the file `name`, a link at it rather than what it leads to, and nothing where
    /// nothing is there, or no directory on the way to it beneath the shared one.
    ///
    /// # Errors
    ///
    /// [`Unshared`] where a directory on the way is a link, a directory stands at the name,
    /// or a step fails.
    pub async fn remove(&self, name: &SharedName) -> Result<(), Unshared> {
        let (directory, beneath) = (self.directory.clone(), self.beneath.clone());
        let owned = name.clone();
        tokio::task::spawn_blocking(move || removed(&directory, &beneath, owned.as_str()))
            .await
            .map_err(failed(name.as_str()))?
    }

    /// When the file `name` was last written, in whole Unix seconds, or none where nothing
    /// is there, or no directory on the way to it beneath the shared one, following no
    /// link.
    ///
    /// # Errors
    ///
    /// [`Unshared`] where a directory on the way or the file is a link, the file is not a
    /// plain file with one name, or a step fails.
    pub async fn modified(&self, name: &SharedName) -> Result<Option<i64>, Unshared> {
        let (directory, beneath) = (self.directory.clone(), self.beneath.clone());
        let owned = name.clone();
        tokio::task::spawn_blocking(move || modified(&directory, &beneath, owned.as_str()))
            .await
            .map_err(failed(name.as_str()))?
    }

    /// The name of each plain file with no other name in this directory, in order, or none
    /// where no directory on the way to it is there, following no link; a link, a
    /// directory or anything else in it is passed over.
    ///
    /// # Errors
    ///
    /// [`Unshared`] where a directory on the way is a link, the directory holds more than
    /// [`MOST_NAMES`] names, or a step fails.
    pub async fn names(&self) -> Result<Vec<SharedName>, Unshared> {
        let (directory, beneath) = (self.directory.clone(), self.beneath.clone());
        let shown = directory.display().to_string();
        tokio::task::spawn_blocking(move || {
            listed(&directory, &beneath, MOST_NAMES, Listing::Files)
        })
        .await
        .map_err(failed(&shown))?
    }

    /// The name of each directory in this directory, in order, or none where no directory
    /// on the way to it is there, following no link; a link, a file or anything else in it
    /// is passed over.
    ///
    /// # Errors
    ///
    /// [`Unshared`] where a directory on the way is a link, the directory holds more than
    /// [`MOST_NAMES`] directories, or a step fails.
    pub async fn directories(&self) -> Result<Vec<SharedName>, Unshared> {
        let (directory, beneath) = (self.directory.clone(), self.beneath.clone());
        let shown = directory.display().to_string();
        tokio::task::spawn_blocking(move || {
            listed(&directory, &beneath, MOST_NAMES, Listing::Directories)
        })
        .await
        .map_err(failed(&shown))?
    }
}

/// What a directory is listed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Listing {
    /// The plain files with one name in it.
    Files,
    /// The directories in it.
    Directories,
}

impl Listing {
    /// Whether `name`, seen as `held` without following a link, is listed.
    fn lists(self, held: &Stat, name: &str) -> bool {
        match self {
            Self::Files => alone(held, name).is_ok(),
            Self::Directories => FileType::from_raw_mode(held.st_mode) == FileType::Directory,
        }
    }
}

/// What a step that failed on the file `name` is reported as.
fn failed<E: std::fmt::Display>(name: &str) -> impl FnOnce(E) -> Unshared + '_ {
    move |why| Unshared::Failed(name.to_owned(), why.to_string())
}

/// The directory at `path`, opened once and refused where it is a link, then each
/// directory `beneath` it in turn through the handle of the one above; none where one
/// beneath it is not there.
fn opened(path: &Path, beneath: &[SharedName]) -> Result<Option<OwnedFd>, Unshared> {
    const DIRECTORY: OFlags = OFlags::RDONLY
        .union(OFlags::DIRECTORY)
        .union(OFlags::NOFOLLOW)
        .union(OFlags::CLOEXEC);
    let refused = |shown: String| {
        move |why| match why {
            Errno::LOOP | Errno::NOTDIR => Unshared::Linked(shown),
            other => Unshared::Failed(shown, other.to_string()),
        }
    };
    let mut directory =
        openat(CWD, path, DIRECTORY, Mode::empty()).map_err(refused(path.display().to_string()))?;
    for name in beneath {
        directory = match openat(&directory, name.as_str(), DIRECTORY, Mode::empty()) {
            Ok(within) => within,
            Err(Errno::NOENT) => return Ok(None),
            Err(why) => return Err(refused(name.as_str().to_owned())(why)),
        };
    }
    Ok(Some(directory))
}

/// Write `contents` to `name` in the directory at `path`, or beneath it, through its
/// handle alone.
fn written(
    path: &Path,
    beneath: &[SharedName],
    name: &str,
    contents: &[u8],
    mode: u32,
) -> Result<(), Unshared> {
    let directory = opened(path, beneath)?.ok_or_else(|| {
        Unshared::Failed(name.to_owned(), "its directory is not there".to_owned())
    })?;
    let staging = format!(".{name}{STAGING}");
    unlinked(&directory, &staging, name)?;
    let permitted =
        Mode::from_bits_truncate(rustix::fs::RawMode::try_from(mode & KEPT).unwrap_or_default());
    let created = openat(
        &directory,
        staging.as_str(),
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        permitted,
    )
    .map_err(failed(name))?;
    let moved = filled(created, name, contents, permitted).and_then(|()| {
        renameat(&directory, staging.as_str(), &directory, name).map_err(failed(name))
    });
    if moved.is_err() {
        let _ = unlinkat(&directory, staging.as_str(), AtFlags::empty());
        return moved;
    }
    let _ = fsync(&directory);
    Ok(())
}

/// Remove `name` from the directory at `path`, or beneath it, through its handle alone.
fn removed(path: &Path, beneath: &[SharedName], name: &str) -> Result<(), Unshared> {
    let Some(directory) = opened(path, beneath)? else {
        return Ok(());
    };
    unlinked(&directory, name, name)?;
    let _ = fsync(&directory);
    Ok(())
}

/// Remove `entry` from `directory`, never following a link at it, and nothing where nothing
/// is there: refused where a directory stands there, and a step that fails names `name`.
fn unlinked(directory: &OwnedFd, entry: &str, name: &str) -> Result<(), Unshared> {
    match unlinkat(directory, entry, AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => Ok(()),
        Err(Errno::ISDIR | Errno::PERM) => Err(Unshared::Linked(entry.to_owned())),
        Err(why) => Err(failed(name)(why)),
    }
}

/// Write `contents` into the file `name` just created, set its mode and flush it.
fn filled(created: OwnedFd, name: &str, contents: &[u8], mode: Mode) -> Result<(), Unshared> {
    alone(&fstat(&created).map_err(failed(name))?, name)?;
    fchmod(&created, mode).map_err(failed(name))?;
    let mut file = std::fs::File::from(created);
    file.write_all(contents).map_err(failed(name))?;
    fsync(&file).map_err(failed(name))
}

/// Refuse the file `name` described by `held` unless it is a plain file with no other
/// name, so neither a link, a device, a pipe nor a file hardlinked in from elsewhere is
/// read or written.
fn alone(held: &Stat, name: &str) -> Result<(), Unshared> {
    if FileType::from_raw_mode(held.st_mode) == FileType::RegularFile && held.st_nlink == 1 {
        Ok(())
    } else {
        Err(Unshared::Linked(name.to_owned()))
    }
}

/// What `name` in the directory at `path`, or beneath it, holds, through its handle
/// alone: looked at without following a link and refused before it is opened unless it
/// is a plain file with one name, then looked at again through the handle opened, and
/// read bounded.
fn read(path: &Path, beneath: &[SharedName], name: &str) -> Result<Option<Vec<u8>>, Unshared> {
    let Some(directory) = opened(path, beneath)? else {
        return Ok(None);
    };
    if seen(&directory, name)?.is_none() {
        return Ok(None);
    }
    let file = openat(
        &directory,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(failed(name))?;
    alone(&fstat(&file).map_err(failed(name))?, name)?;
    let mut bytes = Vec::new();
    std::fs::File::from(file)
        .take(LARGEST + 1)
        .read_to_end(&mut bytes)
        .map_err(failed(name))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > LARGEST {
        return Err(Unshared::Large(name.to_owned()));
    }
    Ok(Some(bytes))
}

/// `name` in `directory`, looked at without following a link, or none where nothing is
/// there; refused unless it is a plain file with one name.
fn seen(directory: &OwnedFd, name: &str) -> Result<Option<Stat>, Unshared> {
    match statat(directory, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(seen) => alone(&seen, name).map(|()| Some(seen)),
        Err(Errno::NOENT) => Ok(None),
        Err(why) => Err(failed(name)(why)),
    }
}

/// When `name` in the directory at `path`, or beneath it, was last written, in whole Unix
/// seconds, looked at through the directory's handle without following a link.
fn modified(path: &Path, beneath: &[SharedName], name: &str) -> Result<Option<i64>, Unshared> {
    let Some(directory) = opened(path, beneath)? else {
        return Ok(None);
    };
    Ok(seen(&directory, name)?.map(|seen| seen.st_mtime))
}

/// The name of each entry `listing` lists in the directory at `path`, or beneath it,
/// through its handle alone, in order, refused where there are more than `most`.
fn listed(
    path: &Path,
    beneath: &[SharedName],
    most: usize,
    listing: Listing,
) -> Result<Vec<SharedName>, Unshared> {
    let Some(directory) = opened(path, beneath)? else {
        return Ok(Vec::new());
    };
    let shown = beneath.last().map_or_else(
        || path.display().to_string(),
        |name| name.as_str().to_owned(),
    );
    let mut names = Vec::new();
    for entry in Dir::read_from(&directory).map_err(failed(&shown))? {
        let entry = entry.map_err(failed(&shown))?;
        let Ok(name) = entry.file_name().to_str() else {
            continue;
        };
        let Ok(name) = SharedName::new(name) else {
            continue;
        };
        let listed = statat(&directory, name.as_str(), AtFlags::SYMLINK_NOFOLLOW)
            .is_ok_and(|seen| listing.lists(&seen, name.as_str()));
        if !listed {
            continue;
        }
        if names.len() == most {
            return Err(Unshared::Failed(
                shown,
                format!("it holds more than {most} names"),
            ));
        }
        names.push(name);
    }
    names.sort_by(|one, other| one.as_str().cmp(other.as_str()));
    Ok(names)
}

#[cfg(test)]
mod tests;
