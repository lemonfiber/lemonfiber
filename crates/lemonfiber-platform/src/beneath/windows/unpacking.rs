//! Unpacking into a directory on Windows, where no writer is root and each step is looked at
//! first.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use super::super::{drawn, unguessed};
use crate::fs::{created, shared_directory};

/// An archive being unpacked into a directory: every entry goes into a staging directory inside
/// it first, and each takes its place in one rename once all of them are there.
#[derive(Debug)]
pub struct Unpacking {
    /// The directory unpacked into.
    target: PathBuf,
    /// The staging directory inside it.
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
        for left in names(target)? {
            if drawn(&left, begins) {
                cleared(&target.join(left))?;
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
        shared_directory(target)?;
        let at = target.join(unguessed(begins));
        std::fs::create_dir(&at)?;
        Ok(Self {
            target: target.to_path_buf(),
            at,
        })
    }

    /// Where the staging directory is.
    #[must_use]
    pub fn at(&self) -> &Path {
        &self.at
    }

    /// The directory `names` lead to in the staging one, made with each one above it.
    ///
    /// # Errors
    ///
    /// Where a step is refused.
    pub fn directory(&self, names: &[&OsStr]) -> io::Result<()> {
        shared_directory(&self.beneath(names))
    }

    /// The file `last` in the directory `above` leads to, made new in place of whatever stands
    /// there.
    ///
    /// # Errors
    ///
    /// Where a step is refused.
    pub fn file(&self, above: &[&OsStr], last: &OsStr, mode: u32) -> io::Result<File> {
        self.directory(above)?;
        let at = self.beneath(above).join(last);
        let _ = std::fs::remove_file(&at);
        created(&at, mode)
    }

    fn beneath(&self, names: &[&OsStr]) -> PathBuf {
        names.iter().fold(self.at.clone(), |at, name| at.join(name))
    }

    /// Whether a file lies anywhere in the staging directory.
    ///
    /// # Errors
    ///
    /// Where one of its directories cannot be read.
    pub fn holds_a_file(&self) -> io::Result<bool> {
        holding(&self.at)
    }

    /// What the staging directory holds at its top.
    ///
    /// # Errors
    ///
    /// Where it cannot be read.
    pub fn staged(&self) -> io::Result<Vec<OsString>> {
        names(&self.at)
    }

    /// Whether anything stands at `name` in the directory unpacked into, a link included.
    #[must_use]
    pub fn stands(&self, name: &OsStr) -> bool {
        std::fs::symlink_metadata(self.target.join(name)).is_ok()
    }

    /// Move what stands at `name` in the directory unpacked into to `aside` there.
    ///
    /// # Errors
    ///
    /// Where the platform refuses the move.
    pub fn set_aside(&self, name: &OsStr, aside: &OsStr) -> io::Result<()> {
        std::fs::rename(self.target.join(name), self.target.join(aside))
    }

    /// Move the staged `name` to its place.
    ///
    /// # Errors
    ///
    /// Where the platform refuses the move.
    pub fn place(&self, name: &OsStr) -> io::Result<()> {
        std::fs::rename(self.at.join(name), self.target.join(name))
    }

    /// Take away what stands at `name` in the directory unpacked into, with all it holds.
    ///
    /// # Errors
    ///
    /// Where something of it cannot be taken away.
    pub fn take_away(&self, name: &OsStr) -> io::Result<()> {
        cleared(&self.target.join(name))
    }

    /// Take the staging directory away with all it holds.
    ///
    /// # Errors
    ///
    /// Where something of it cannot be taken away.
    pub fn end(&self) -> io::Result<()> {
        cleared(&self.at)
    }
}

/// The names in the directory `at`.
fn names(at: &Path) -> io::Result<Vec<OsString>> {
    std::fs::read_dir(at)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect()
}

/// Take away what stands at `at`, whatever it is.
fn cleared(at: &Path) -> io::Result<()> {
    match std::fs::symlink_metadata(at) {
        Ok(found) if found.is_dir() => std::fs::remove_dir_all(at),
        Ok(_) => std::fs::remove_file(at),
        Err(_) => Ok(()),
    }
}

/// Whether a file lies anywhere beneath the directory `at`.
fn holding(at: &Path) -> io::Result<bool> {
    for entry in std::fs::read_dir(at)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_file() || (kind.is_dir() && holding(&entry.path())?) {
            return Ok(true);
        }
    }
    Ok(false)
}
