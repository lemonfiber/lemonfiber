//! A tree that is copied on Windows, where no writer is root and each step is looked at first.

use std::ffi::OsStr;
use std::fs::{File, Metadata};
use std::io;
use std::path::{Path, PathBuf};

use super::super::{Inside, Kind, Taken};
use crate::fs::settled::unfollowed;

/// What a copy is taken of.
#[derive(Debug)]
pub enum Source {
    /// A plain file, opened to be read.
    File(File),
    /// A directory.
    Directory(Tree),
    /// Neither, and so nothing that is copied.
    Other,
}

impl Source {
    /// What stands at `at`, a link there or on the way followed.
    ///
    /// # Errors
    ///
    /// Where nothing is there, or the platform refuses.
    pub fn at(at: &Path) -> io::Result<Self> {
        let found = std::fs::metadata(at)?;
        if found.is_dir() {
            let at = at.to_path_buf();
            return Ok(Self::Directory(Tree { at }));
        }
        if found.is_file() {
            return Ok(Self::File(File::open(at)?));
        }
        Ok(Self::Other)
    }
}

/// A directory being copied.
#[derive(Debug)]
pub struct Tree {
    /// Where it is.
    at: PathBuf,
}

impl Tree {
    /// Where it is.
    #[must_use]
    pub fn at(&self) -> &Path {
        &self.at
    }

    /// What it is, as the platform keeps it.
    ///
    /// # Errors
    ///
    /// Where the platform refuses.
    pub fn metadata(&self) -> io::Result<Metadata> {
        std::fs::metadata(&self.at)
    }

    /// Everything in it, in the order of its names, no link followed.
    ///
    /// # Errors
    ///
    /// Where it cannot be read.
    pub fn entries(&self) -> io::Result<Vec<Inside>> {
        let mut found = std::fs::read_dir(&self.at)?
            .map(|entry| {
                let entry = entry?;
                let looked = entry.metadata()?;
                Ok(Inside {
                    name: entry.file_name(),
                    kind: if looked.is_file() {
                        Kind::File
                    } else if looked.is_dir() {
                        Kind::Directory
                    } else if looked.is_symlink() {
                        Kind::Link
                    } else {
                        Kind::Other
                    },
                    bytes: looked.len(),
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        found.sort_by(|one, other| one.name.cmp(&other.name));
        Ok(found)
    }

    /// The directory `name` in it, never through a link.
    ///
    /// # Errors
    ///
    /// Where it is not there or is no directory any more.
    pub fn directory(&self, name: &OsStr) -> io::Result<Self> {
        let at = self.at.join(name);
        if std::fs::symlink_metadata(&at)?.is_dir() {
            Ok(Self { at })
        } else {
            Err(io::Error::other(unfollowed(&at)))
        }
    }

    /// The plain file `name` in it, opened to be read, never through a link.
    ///
    /// # Errors
    ///
    /// Where it is not there, is no plain file any more, or cannot be read.
    pub fn file(&self, name: &OsStr) -> io::Result<File> {
        let at = self.at.join(name);
        if std::fs::symlink_metadata(&at)?.is_file() {
            File::open(&at)
        } else {
            Err(io::Error::other(unfollowed(&at)))
        }
    }

    /// The same, where no file is root's.
    ///
    /// # Errors
    ///
    /// Where [`file`](Self::file) refuses it.
    pub fn taken(&self, name: &OsStr) -> io::Result<Taken> {
        self.file(name)
            .map(|file| Taken::File { file, roots: false })
    }
}
