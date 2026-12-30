//! Unpacking into a directory that may be somebody else's, all of it through the handle of that
//! directory and the one of the staging directory inside it.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use rustix::fd::OwnedFd;
use rustix::fs::{fstat, openat, renameat, statat, unlinkat, AtFlags, FileType, Mode, OFlags};
use rustix::io::Errno;

use super::super::{drawn, unguessed};
use super::begun::new;
use super::reached::{entries, fresh, reached, step};
use super::same;
use crate::fs::{OWNER_DIRECTORY, SHARED_DIRECTORY};

/// An archive being unpacked into a directory: every entry goes into a staging directory inside
/// it first, and each takes its place in one rename once all of them are there.
///
/// The directory and the staging one are held from beginning to end, so nothing put at either's
/// name meanwhile is written to, moved from or taken away.
#[derive(Debug)]
pub struct Unpacking {
    /// The directory unpacked into.
    target: OwnedFd,
    /// The staging directory inside it.
    staging: OwnedFd,
    /// Its name there.
    name: OsString,
    /// Where it is, to be named.
    at: PathBuf,
}

impl Unpacking {
    /// Take away what an unpacking into `target` that stopped left there: every name
    /// [`drawn`] knows as one that begins with `begins`.
    ///
    /// # Errors
    ///
    /// Where `target` cannot be read, or something there cannot be taken away.
    pub fn swept(target: &Path, begins: &str) -> io::Result<()> {
        let held = reached(target, None)?;
        for left in entries(&held)? {
            if drawn(&left, begins) {
                cleared(&held, &left)?;
            }
        }
        Ok(())
    }

    /// Begin unpacking into `target`, made where it is not there, its staging directory under a
    /// name that begins with `begins` and that nobody can tell beforehand.
    ///
    /// # Errors
    ///
    /// Where a step is refused.
    pub fn begin(target: &Path, begins: &str) -> io::Result<Self> {
        let held = reached(target, Some(SHARED_DIRECTORY))?;
        let name = unguessed(begins);
        Ok(Self {
            staging: fresh(&held, &name, OWNER_DIRECTORY)?,
            at: target.join(&name),
            target: held,
            name,
        })
    }

    /// Where the staging directory is, to be named and never to be opened by.
    #[must_use]
    pub fn at(&self) -> &Path {
        &self.at
    }

    /// The directory `names` lead to in the staging one, made with each one above it.
    ///
    /// # Errors
    ///
    /// Where a step is a link or is refused.
    pub fn directory(&self, names: &[&OsStr]) -> io::Result<()> {
        self.reach(names).map(drop)
    }

    /// The file `last` in the directory `above` leads to, made new with `mode` in place of
    /// whatever stands there.
    ///
    /// # Errors
    ///
    /// Where a step is a link or is refused.
    pub fn file(&self, above: &[&OsStr], last: &OsStr, mode: u32) -> io::Result<File> {
        let here = self.reach(above)?;
        let _ = unlinkat(&here, last, AtFlags::empty());
        Ok(new(&here, last, mode)?)
    }

    fn reach(&self, names: &[&OsStr]) -> io::Result<OwnedFd> {
        let mut here = self.staging.try_clone()?;
        for name in names {
            here = step(&here, name, Some(SHARED_DIRECTORY))?;
        }
        Ok(here)
    }

    /// Whether a file lies anywhere in the staging directory.
    ///
    /// # Errors
    ///
    /// Where one of its directories cannot be read.
    pub fn holds_a_file(&self) -> io::Result<bool> {
        Ok(holding(&self.staging)?)
    }

    /// What the staging directory holds at its top.
    ///
    /// # Errors
    ///
    /// Where it cannot be read.
    pub fn staged(&self) -> io::Result<Vec<OsString>> {
        Ok(entries(&self.staging)?)
    }

    /// Whether anything stands at `name` in the directory unpacked into, a link included.
    #[must_use]
    pub fn stands(&self, name: &OsStr) -> bool {
        statat(&self.target, name, AtFlags::SYMLINK_NOFOLLOW).is_ok()
    }

    /// Move what stands at `name` in the directory unpacked into to `aside` there.
    ///
    /// # Errors
    ///
    /// Where the platform refuses the move.
    pub fn set_aside(&self, name: &OsStr, aside: &OsStr) -> io::Result<()> {
        Ok(renameat(&self.target, name, &self.target, aside)?)
    }

    /// Move the staged `name` to its place.
    ///
    /// # Errors
    ///
    /// Where the platform refuses the move.
    pub fn place(&self, name: &OsStr) -> io::Result<()> {
        Ok(renameat(&self.staging, name, &self.target, name)?)
    }

    /// Take away what stands at `name` in the directory unpacked into, with all it holds.
    ///
    /// # Errors
    ///
    /// Where something of it cannot be taken away.
    pub fn take_away(&self, name: &OsStr) -> io::Result<()> {
        Ok(cleared(&self.target, name)?)
    }

    /// Take the staging directory away with all it holds, unless something else stands at its
    /// name.
    ///
    /// # Errors
    ///
    /// Where something of it cannot be taken away.
    pub fn end(&self) -> io::Result<()> {
        let there = statat(&self.target, &self.name, AtFlags::SYMLINK_NOFOLLOW)?;
        if same(&there, &fstat(&self.staging)?) {
            cleared(&self.target, &self.name)?;
        }
        Ok(())
    }
}

/// The directory `name` in the one `here` holds, opened to be listed, never through a link.
pub(super) fn listed(here: &OwnedFd, name: &OsStr) -> rustix::io::Result<OwnedFd> {
    let opening = OFlags::DIRECTORY | OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    openat(here, name, opening | OFlags::NOFOLLOW, Mode::empty())
}

/// What stands at `name` in the directory `here`, no link followed; nothing where nothing does.
fn kind(here: &OwnedFd, name: &OsStr) -> rustix::io::Result<Option<FileType>> {
    match statat(here, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(found) => Ok(Some(FileType::from_raw_mode(found.st_mode))),
        Err(Errno::NOENT) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Take away `name` in the directory `here`, with all it holds, no link followed.
pub(super) fn cleared(here: &OwnedFd, name: &OsStr) -> rustix::io::Result<()> {
    match kind(here, name)? {
        None => Ok(()),
        Some(FileType::Directory) => {
            let held = listed(here, name)?;
            for beneath in entries(&held)? {
                cleared(&held, &beneath)?;
            }
            unlinkat(here, name, AtFlags::REMOVEDIR)
        }
        Some(_) => unlinkat(here, name, AtFlags::empty()),
    }
}

/// Whether a file lies anywhere beneath the directory `here`.
fn holding(here: &OwnedFd) -> rustix::io::Result<bool> {
    for name in entries(here)? {
        let held = match kind(here, &name)? {
            Some(FileType::RegularFile) => true,
            Some(FileType::Directory) => holding(&listed(here, &name)?)?,
            _ => false,
        };
        if held {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests;
