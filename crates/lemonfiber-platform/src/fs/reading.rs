//! Reading what is lemonfiber's own, reached as it is reached to be written: beneath a
//! directory of lemonfiber's through no link, and for root nowhere through what somebody else
//! can change.

use std::ffi::OsString;
use std::fs::{File, FileType, Metadata};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

/// The plain file `at`, opened to be read.
///
/// # Errors
///
/// Where it is not there or no plain file; where a link stands on the way, or at its name, that
/// this writer follows none through; where the writer is root and another name leads to a file
/// that is not its directory's owner's; or where the platform refuses.
#[cfg(unix)]
pub fn reading(at: impl AsRef<Path>) -> io::Result<File> {
    crate::beneath::reading(at.as_ref())
}

/// The plain file `at`, opened to be read.
///
/// # Errors
///
/// Where it is not there, where a link stands at its name or on the way beneath a directory of
/// lemonfiber's, or where the platform refuses.
#[cfg(not(unix))]
pub fn reading(at: impl AsRef<Path>) -> io::Result<File> {
    unlinked(at.as_ref())?;
    let file = File::open(at.as_ref())?;
    unlinked(at.as_ref())?;
    Ok(file)
}

/// Refuse `at` where it lies beneath a directory of lemonfiber's and a link stands on the way to
/// it or at its name.
#[cfg(not(unix))]
fn unlinked(at: &Path) -> io::Result<()> {
    super::settled::beneath_a_root(at)
        .and_then(|_| super::settled::link_towards(at))
        .map_or(Ok(()), |link| {
            Err(io::Error::other(super::settled::unfollowed(&link)))
        })
}

/// The same, and refused through a link at its own name whoever reads it.
///
/// # Errors
///
/// Where [`reading`] refuses it, or a link stands at its name.
#[cfg(unix)]
pub fn reading_itself(at: impl AsRef<Path>) -> io::Result<File> {
    crate::beneath::reading_itself(at.as_ref())
}

/// The same, and refused through a link at its own name whoever reads it.
///
/// # Errors
///
/// Where [`reading`] refuses it, or a link stands at its name.
#[cfg(not(unix))]
pub fn reading_itself(at: impl AsRef<Path>) -> io::Result<File> {
    let at = at.as_ref();
    let itself = || match std::fs::symlink_metadata(at) {
        Ok(found) if found.is_symlink() => Err(io::Error::other(super::settled::unfollowed(at))),
        looked => looked.map(drop),
    };
    itself()?;
    let file = reading(at)?;
    itself()?;
    Ok(file)
}

/// The plain file `at`, opened to be read, where somebody may have made a link of it or of a
/// directory on the way: followed as [`Source::at`](crate::beneath::Source::at) says, which
/// leads root to nothing but what is that person's own.
///
/// # Errors
///
/// Where it is not there or no plain file, or a link leads where it may not be followed.
pub fn led(at: impl AsRef<Path>) -> io::Result<File> {
    match crate::beneath::Source::at(at.as_ref())? {
        crate::beneath::Source::File(file) => Ok(file),
        _ => Err(io::Error::other(format!(
            "{} is no plain file",
            at.as_ref().display()
        ))),
    }
}

/// What the file `at` holds as text, opened as [`led`] opens it.
///
/// # Errors
///
/// Where [`led`] refuses it, or it cannot be read or is no text.
pub fn led_text(at: impl AsRef<Path>) -> io::Result<String> {
    let mut held = String::new();
    led(at)?.read_to_string(&mut held)?;
    Ok(held)
}

/// Why what stands at `at` is not opened: a file as [`reading`] opens it, a directory to list what
/// is in it and to go into it. Nothing where it is, or where nothing is there.
#[must_use]
pub fn refused(at: impl AsRef<Path>) -> Option<io::Error> {
    let at = at.as_ref();
    let found = std::fs::symlink_metadata(at).ok()?;
    let opened = if found.is_dir() {
        std::fs::read_dir(at).and_then(|_| std::fs::metadata(at.join(".")).map(drop))
    } else {
        reading(at).map(drop)
    };
    opened
        .err()
        .filter(|why| why.kind() != io::ErrorKind::NotFound)
}

/// What the file `at` holds, opened as [`reading`] opens it.
///
/// # Errors
///
/// Where [`reading`] refuses it, or it cannot be read.
pub fn bytes(at: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    let mut held = Vec::new();
    reading(at)?.read_to_end(&mut held)?;
    Ok(held)
}

/// What the file `at` holds as text, opened as [`reading`] opens it.
///
/// # Errors
///
/// Where [`reading`] refuses it, or it cannot be read or is no text.
pub fn text(at: impl AsRef<Path>) -> io::Result<String> {
    let mut held = String::new();
    reading(at)?.read_to_string(&mut held)?;
    Ok(held)
}

/// One entry of a directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The directory it is in.
    within: PathBuf,
    /// Its name there.
    name: OsString,
}

impl Entry {
    /// Where it is.
    #[must_use]
    pub fn path(&self) -> PathBuf {
        self.within.join(&self.name)
    }

    /// Its name in its directory.
    #[must_use]
    pub fn file_name(&self) -> OsString {
        self.name.clone()
    }

    /// What it is, no link followed.
    ///
    /// # Errors
    ///
    /// Where it is gone, or the platform refuses.
    pub fn metadata(&self) -> io::Result<Metadata> {
        std::fs::symlink_metadata(self.path())
    }

    /// Which kind of thing it is, no link followed.
    ///
    /// # Errors
    ///
    /// Where it is gone, or the platform refuses.
    pub fn file_type(&self) -> io::Result<FileType> {
        self.metadata().map(|found| found.file_type())
    }
}

/// Everything in the directory `at`, reached as one that is written in is.
///
/// # Errors
///
/// Where it is not there, is reached through a link this writer follows none through, or cannot
/// be read.
pub fn listing(at: impl AsRef<Path>) -> io::Result<Vec<Entry>> {
    let within = at.as_ref();
    let entry = |name| Entry {
        within: within.to_path_buf(),
        name,
    };
    Ok(named(within)?.into_iter().map(entry).collect())
}

#[cfg(unix)]
fn named(at: &Path) -> io::Result<Vec<OsString>> {
    crate::beneath::names(at)
}

#[cfg(not(unix))]
fn named(at: &Path) -> io::Result<Vec<OsString>> {
    unlinked(at)?;
    std::fs::read_dir(at)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect()
}

#[cfg(test)]
mod tests;
