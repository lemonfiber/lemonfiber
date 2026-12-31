//! What is read: a file or a directory at a path of its own, and a tree that is copied, each
//! through the handle of the directory it is in.
//!
//! Root reads nothing that somebody else led it to. A file is opened through no link, and one
//! that another name leads to only where it belongs to whoever its directory does, since a
//! second name is how somebody puts a file they may not read in a directory of their own. A file
//! of root's in such a directory may be one of those whose other name has gone since, so it is
//! opened only where this run made it, and copied with the rest of a tree.

use std::ffi::{OsStr, OsString};
use std::fs::{File, Metadata};
use std::io;
use std::path::{Path, PathBuf};

use rustix::fd::OwnedFd;
use rustix::fs::{fstat, openat, statat, AtFlags, FileType, Mode, OFlags, Stat, CWD};
use rustix::io::Errno;
use rustix::process::geteuid;

use super::super::{Inside, Kind, Taken};
use super::begun::{astray, beside, regular, sole, Names, Unopened};
use super::reached::{entries, met, naming, reached, Way};
use super::unpacking::listed;
use crate::fs::beneath_a_root;

/// How a file is opened to be read: never waiting on a pipe put at its name.
const OPENING: OFlags = OFlags::RDONLY
    .union(OFlags::NONBLOCK)
    .union(OFlags::CLOEXEC);

/// The plain file `at`, opened to be read, reached as one that is written there is.
///
/// # Errors
///
/// Where it is not there or no plain file; where a link stands on the way, or at its name, that
/// this writer follows none through; where the writer is root and another name leads to a file
/// that is not its directory's owner's, or it is root's in a directory of somebody else's; or
/// where the platform refuses.
pub fn reading(at: &Path) -> io::Result<File> {
    if geteuid().is_root() || beneath_a_root(at).is_some() {
        return reading_itself(at);
    }
    let file = openat(CWD, at, OPENING, Mode::empty())?;
    if !regular(&fstat(&file)?) {
        return Err(Unopened::Led.into());
    }
    Ok(File::from(file))
}

/// The same, and refused through a link at its own name whoever reads it.
///
/// # Errors
///
/// Where [`reading`] refuses it, or a link stands at its name.
pub fn reading_itself(at: &Path) -> io::Result<File> {
    let (here, name) = beside(at)?;
    Ok(read_in((&here, name), Names::Read).map_err(|error| met(at, error))??)
}

/// The plain file `name` in the directory `here`, opened to be read through no link where root
/// opens one as `names` says; or why it is not opened.
pub(super) fn read_in(
    (here, name): (&OwnedFd, &OsStr),
    names: Names,
) -> rustix::io::Result<Result<File, Unopened>> {
    let open = || openat(here, name, OPENING | OFlags::NOFOLLOW, Mode::empty());
    Ok(sole((here, name), names.here(), &open)?.map(File::from))
}

/// The names in the directory `at`, reached as one that is written in is.
///
/// # Errors
///
/// Where it is not there, is reached through a link this writer follows none through, or cannot
/// be read.
pub fn names(at: &Path) -> io::Result<Vec<OsString>> {
    let held = reached(at, None).map_err(|error| met(at, error))?;
    Ok(entries(&held)?)
}

/// What a copy is taken of, held open.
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
    /// What stands at `at`, a link there or on the way followed only as far as this writer
    /// may: root one of its own that nobody else can change, or one of somebody's that leads to
    /// a directory of theirs, and any other writer where it leads.
    ///
    /// # Errors
    ///
    /// Where nothing is there, a link leads where it may not be followed, root is led to a file
    /// by a second name, or the platform refuses.
    pub fn at(at: &Path) -> io::Result<Self> {
        if geteuid().is_root() {
            let led = Self::led(at).map_err(|error| naming(at, error, leading_away))?;
            return led.map_err(|why| unpacked(at, why));
        }
        let found = std::fs::metadata(at)?;
        if found.is_dir() {
            let opening = OPENING | OFlags::DIRECTORY;
            return Ok(Self::Directory(Tree {
                held: openat(CWD, at, opening, Mode::empty())?,
                at: at.to_path_buf(),
            }));
        }
        if found.is_file() {
            return reading(&std::fs::canonicalize(at)?).map(Self::File);
        }
        Ok(Self::Other)
    }

    /// The same for root; or why it is not copied where another name leads to a file that is not
    /// its directory's owner's.
    fn led(at: &Path) -> rustix::io::Result<Result<Self, Unopened>> {
        let whole = std::path::absolute(at).map_err(|_| Errno::INVAL)?;
        let way = Way::ended(&whole)?;
        let mut left = way.left.iter();
        match (left.next(), left.next()) {
            (None, _) => {
                let held = openat(&way.here, ".", OPENING | OFlags::DIRECTORY, Mode::empty())?;
                let at = at.to_path_buf();
                Ok(Ok(Self::Directory(Tree { held, at })))
            }
            (Some(name), None) => {
                let found = statat(&way.here, name, AtFlags::SYMLINK_NOFOLLOW)?;
                if regular(&found) {
                    Ok(read_in((&way.here, name), Names::Read)?.map(Self::File))
                } else {
                    Ok(Ok(Self::Other))
                }
            }
            _ => Err(Errno::NOENT),
        }
    }
}

/// That `at` is not copied, and `why`.
fn unpacked(at: &Path, why: Unopened) -> io::Error {
    io::Error::other(format!("{}: {}", at.display(), why.why()))
}

/// Why root does not copy what `link` leads to, and what to do about it.
fn leading_away(link: &Path) -> String {
    format!(
        "{} is a link to what is not its owner's, or one somebody else could change, and root \
         copies nothing through one: run this as the user it belongs to, or put what it leads \
         to in its place",
        link.display()
    )
}

/// What stands at `name` in a tree, read as `found`.
fn inside(name: OsString, found: &Stat) -> Inside {
    let kind = match FileType::from_raw_mode(found.st_mode) {
        FileType::RegularFile => Kind::File,
        FileType::Directory => Kind::Directory,
        FileType::Symlink => Kind::Link,
        _ => Kind::Other,
    };
    let bytes = u64::try_from(found.st_size).unwrap_or_default();
    Inside { name, kind, bytes }
}

/// A directory being copied, held open, so that nothing put at its name meanwhile is copied in
/// its place.
#[derive(Debug)]
pub struct Tree {
    /// Its handle.
    held: OwnedFd,
    /// Where it is, to be named and never to be opened by.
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
        File::from(self.held.try_clone()?).metadata()
    }

    /// Everything in it, in the order of its names, no link followed.
    ///
    /// # Errors
    ///
    /// Where it cannot be read.
    pub fn entries(&self) -> io::Result<Vec<Inside>> {
        let mut names = entries(&self.held)?;
        names.sort();
        let looked = names.into_iter().filter_map(|name| {
            let found = statat(&self.held, &name, AtFlags::SYMLINK_NOFOLLOW);
            let gone = matches!(found, Err(Errno::NOENT));
            (!gone).then(|| {
                found
                    .map(|found| inside(name, &found))
                    .map_err(io::Error::from)
            })
        });
        looked.collect()
    }

    /// The directory `name` in it, never through a link.
    ///
    /// # Errors
    ///
    /// Where it is not there, is no directory any more, or cannot be read.
    pub fn directory(&self, name: &OsStr) -> io::Result<Self> {
        let at = self.at.join(name);
        let held = listed(&self.held, name).map_err(|error| met(&at, error))?;
        Ok(Self { held, at })
    }

    /// The plain file `name` in it, opened to be read, never through a link.
    ///
    /// # Errors
    ///
    /// Where it is not there, is no plain file any more, or cannot be read, and where root is
    /// led to it by a second name or it is root's in a directory of somebody else's.
    pub fn file(&self, name: &OsStr) -> io::Result<File> {
        self.opened(name, Names::Read)?
            .map_err(|why| unpacked(&self.at.join(name), why))
    }

    /// The same in a directory a service keeps its own files in, where one of root's is taken
    /// with the rest, since a service that runs as root writes such files.
    ///
    /// # Errors
    ///
    /// Where it is not there, is no plain file any more, or cannot be read.
    pub fn taken(&self, name: &OsStr) -> io::Result<Taken> {
        let Ok(file) = self.opened(name, Names::Packed)? else {
            return Ok(Taken::Another);
        };
        let roots = astray(&fstat(&file)?, &fstat(&self.held)?);
        Ok(Taken::File { file, roots })
    }

    fn opened(&self, name: &OsStr, names: Names) -> io::Result<Result<File, Unopened>> {
        read_in((&self.held, name), names).map_err(|error| met(&self.at.join(name), error))
    }
}

#[cfg(test)]
mod tests;
