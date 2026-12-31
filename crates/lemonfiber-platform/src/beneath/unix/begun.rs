//! What is made or written at a path of its own: through the handle of the directory it is in,
//! reached as [`super::reached`] reaches one, never through a link at its own name, and
//! belonging to whoever that directory does where the writer is root.

use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Write as _};
use std::path::Path;

use rustix::fd::{AsFd as _, OwnedFd};
use rustix::fs::{
    chownat, fchown, fstat, fsync, openat, renameat, statat, unlinkat, AtFlags, FileType, Gid,
    Mode, OFlags, Stat, Uid,
};
use rustix::io::Errno;
use rustix::process::geteuid;

use super::owning::{inherited, made, noted, ROOT};
use super::reached::{entries, fresh, met, reached, OTHERS_WRITE};
use super::unpacking::cleared;
use super::{permitted, same};
use crate::fs::beneath_a_root;
use crate::fs::settled::belongs;

/// Why a file that is there is not opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unopened {
    /// It is no plain file, or root is led to it by another name.
    Led,
    /// It is root's in a directory of somebody else's, and this run did not make it.
    Roots,
}

impl Unopened {
    /// Why, and what to do about it.
    pub(super) const fn why(self) -> &'static str {
        match self {
            Self::Led => "it is no plain file, or another name leads to it as well",
            Self::Roots => {
                "it belongs to root, in a directory that belongs to somebody else, and this run \
                 did not make it, so what it is cannot be told from here: look at it, and put it \
                 back as a file of that directory's owner where it is lemonfiber's, or take it \
                 away where it is not"
            }
        }
    }
}

impl From<Unopened> for io::Error {
    fn from(unopened: Unopened) -> Self {
        Self::other(unopened.why())
    }
}

/// The directory `at` is in, held open, and the name it has there.
pub(super) fn beside(at: &Path) -> io::Result<(OwnedFd, &OsStr)> {
    let name = at.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    let above = at.parent().unwrap_or(at);
    let here = reached(above, None).map_err(|error| met(above, error))?;
    Ok((here, name))
}

/// Which files are opened, for what is done with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Names {
    /// Any, where the writer is not root.
    Any,
    /// One with one name, or that belongs to whoever its directory does, where root copies it:
    /// a service that runs as root keeps files of root's in the directory it is given.
    Packed,
    /// One of those, and none of root's in a directory of somebody else's, where root reads it.
    Read,
    /// One with one name, and none of root's in a directory of somebody else's, where root
    /// writes it.
    Written,
}

impl Names {
    /// This where the writer is root, and any otherwise.
    pub(super) fn here(self) -> Self {
        if geteuid().is_root() {
            self
        } else {
            Self::Any
        }
    }
}

/// How often a file another was put in place of between two looks is opened again.
const AGAIN: usize = 8;

/// The file `open` opens as `name` in the directory `here`, where it is a plain one that `names`
/// allows; or why it is not opened.
///
/// How many names it has is read at its own name and not from its handle: whoever put it there
/// can take that name away once it is open, and the handle then counts one name fewer.
pub(super) fn sole(
    (here, name): (&OwnedFd, &OsStr),
    names: Names,
    open: &dyn Fn() -> rustix::io::Result<OwnedFd>,
) -> rustix::io::Result<Result<OwnedFd, Unopened>> {
    for _ in 0..AGAIN {
        let file = open()?;
        let held = fstat(&file)?;
        if !regular(&held) {
            return Ok(Err(Unopened::Led));
        }
        if names == Names::Any {
            return Ok(Ok(file));
        }
        let there = match statat(here, name, AtFlags::SYMLINK_NOFOLLOW) {
            Err(Errno::NOENT) => continue,
            there => there?,
        };
        if !same(&there, &held) {
            continue;
        }
        if there.st_nlink != 1 && (names == Names::Written || !theirs(here, &there)?) {
            return Ok(Err(Unopened::Led));
        }
        let left = names != Names::Packed && astray(&there, &fstat(here)?);
        if left && !made(file.as_fd()) {
            return Ok(Err(Unopened::Roots));
        }
        return Ok(Ok(file));
    }
    Ok(Err(Unopened::Led))
}

/// The file `name` in the directory `here`, opened with `flags` where [`sole`] opens the one
/// that is there to be written, and made new with `mode` where nothing is; one that somebody made
/// between the two is opened as well.
pub(super) fn held_or_new(
    (here, name): (&OwnedFd, &OsStr),
    flags: OFlags,
    mode: u32,
) -> rustix::io::Result<Result<OwnedFd, Unopened>> {
    let flags = flags | OFlags::RDWR | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let open = || openat(here, name, flags, Mode::empty());
    let held = || match sole((here, name), Names::Written.here(), &open)? {
        Ok(file) => inherited(&file, here).map(|()| Ok(file)),
        refused => Ok(refused),
    };
    match held() {
        Err(Errno::NOENT) => new(here, name, mode, flags)
            .map(|file| Ok(OwnedFd::from(file)))
            .or_else(|why| held().map_err(|_| why)),
        held => held,
    }
}

/// Whether `found` belongs to whoever the directory `here` does, and, where that is root, nobody
/// else can put a name there.
fn theirs(here: &OwnedFd, found: &Stat) -> rustix::io::Result<bool> {
    let directory = fstat(here)?;
    let kept = directory.st_uid != ROOT || directory.st_mode & OTHERS_WRITE == 0;
    Ok(found.st_uid == directory.st_uid && kept)
}

/// Whether `found` is root's, in `directory`, which is somebody else's.
pub(super) fn astray(found: &Stat, directory: &Stat) -> bool {
    found.st_uid == ROOT && directory.st_uid != ROOT
}

/// Whether `found` is a plain file.
pub(super) fn regular(found: &Stat) -> bool {
    FileType::from_raw_mode(found.st_mode) == FileType::RegularFile
}

/// The file `name` in the directory `here`, made new with `mode`, opened with `flags` beside those
/// every new one is, and given to whoever the directory belongs to; taken away again where it
/// cannot be.
pub(super) fn new(
    here: &OwnedFd,
    name: &OsStr,
    mode: u32,
    flags: OFlags,
) -> rustix::io::Result<File> {
    let flags = flags
        | OFlags::RDWR
        | OFlags::CREATE
        | OFlags::EXCL
        | OFlags::NOFOLLOW
        | OFlags::NONBLOCK
        | OFlags::CLOEXEC;
    let file = openat(here, name, flags, permitted(mode))?;
    noted(&file);
    or_gone(here, name, inherited(&file, here))?;
    Ok(File::from(file))
}

/// `given`, with the file `name` in the directory `here` taken away again where it says that one
/// could not be given to whoever it is for.
fn or_gone(here: &OwnedFd, name: &OsStr, given: rustix::io::Result<()>) -> rustix::io::Result<()> {
    if given.is_err() {
        let _ = unlinkat(here, name, AtFlags::empty());
    }
    given
}

/// `contents` written new as `staging` in the directory `here`, flushed, and renamed over
/// `name`; no staging file left where that fails.
pub(super) fn put(
    here: &OwnedFd,
    (name, staging): (&OsStr, &OsStr),
    contents: &[u8],
    mode: u32,
) -> io::Result<()> {
    let _ = unlinkat(here, staging, AtFlags::empty());
    let mut file = new(here, staging, mode, OFlags::empty())?;
    file.write_all(contents)
        .and_then(|()| file.sync_all())
        .and_then(|()| renameat(here, staging, here, name).map_err(io::Error::from))
        .inspect_err(|_| {
            let _ = unlinkat(here, staging, AtFlags::empty());
        })?;
    let opening = OFlags::DIRECTORY | OFlags::RDONLY | OFlags::CLOEXEC;
    let _ = openat(here, ".", opening, Mode::empty()).and_then(fsync);
    Ok(())
}

/// The file `at`, made new with `mode`.
///
/// # Errors
///
/// Where anything stands at its name, a link included, or the platform refuses.
pub fn created(at: &Path, mode: u32) -> io::Result<File> {
    let (here, name) = beside(at)?;
    Ok(new(&here, name, mode, OFlags::empty())?)
}

/// The file `at`, opened to read and to write, each write at its end where `appending` says so;
/// made with `mode` where nothing is there.
///
/// # Errors
///
/// Where a link or anything but a plain file stands at its name, where the writer is root and
/// another name leads to it or it is root's in a directory of somebody else's, or where the
/// platform refuses.
pub fn opened(at: &Path, mode: u32, appending: bool) -> io::Result<File> {
    let (here, name) = beside(at)?;
    let ends = if appending {
        OFlags::APPEND
    } else {
        OFlags::empty()
    };
    let file = held_or_new((&here, name), ends, mode).map_err(|error| met(at, error))??;
    Ok(File::from(file))
}

/// Whether `file`, in a directory nobody else can change, is a plain file, and one no other name
/// leads to where the writer is root.
fn plain(file: &OwnedFd) -> rustix::io::Result<bool> {
    let found = fstat(file)?;
    Ok(regular(&found) && (!geteuid().is_root() || found.st_nlink == 1))
}

/// `contents` written whole as `staging` beside `at` and moved into place, with `mode`.
///
/// # Errors
///
/// Where the staging file cannot be made, written, flushed or moved.
pub fn written(at: &Path, staging: &OsStr, contents: &[u8], mode: u32) -> io::Result<()> {
    let (here, name) = beside(at)?;
    put(&here, (name, staging), contents, mode)
}

/// Take away the file or the link `at`.
///
/// # Errors
///
/// Where it is not there, or the platform refuses.
pub fn unlinked(at: &Path) -> io::Result<()> {
    let (here, name) = beside(at)?;
    Ok(unlinkat(&here, name, AtFlags::empty())?)
}

/// Take away the directory `at`, which holds nothing.
///
/// # Errors
///
/// Where it is not there or holds something, or the platform refuses.
pub fn emptied(at: &Path) -> io::Result<()> {
    let (here, name) = beside(at)?;
    Ok(unlinkat(&here, name, AtFlags::REMOVEDIR)?)
}

/// Take away what stands at `at`, with all it holds; nothing where nothing does.
///
/// # Errors
///
/// Where something of it cannot be taken away.
pub fn taken_away(at: &Path) -> io::Result<()> {
    match beside(at) {
        Ok((here, name)) => Ok(cleared(&here, name)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

/// Move `from` over `to` in the directory both are in.
///
/// # Errors
///
/// Where they are not in one directory, or the platform refuses.
pub fn renamed(from: &Path, to: &Path) -> io::Result<()> {
    let name = to
        .file_name()
        .filter(|_| from.parent() == to.parent())
        .ok_or(io::ErrorKind::InvalidInput)?;
    let (here, moved) = beside(from)?;
    Ok(renameat(&here, moved, &here, name)?)
}

/// Give `at` to the user `uid` and the group `gid` with all it holds, a link itself and never
/// what it leads to: what a directory holds first and the directory last, so that nobody else can
/// change what is in it before all of it is theirs.
///
/// # Errors
///
/// Where the platform refuses, or another name leads to a file: giving that away gives away what
/// stands at the other name.
pub fn given_over(at: &Path, uid: u32, gid: u32) -> io::Result<()> {
    let (here, name) = beside(at)?;
    given_whole(&here, name, (Uid::from_raw(uid), Gid::from_raw(gid)))?;
    if let Some(real) = beneath_a_root(at) {
        belongs(&real, uid);
    }
    Ok(())
}

/// `name` in the directory `here` given to `to` with all it holds, each through its own handle.
/// A link has none, and root gives one away only in a directory of its own, where nobody else can
/// put a file at its name.
fn given_whole(here: &OwnedFd, name: &OsStr, to: (Uid, Gid)) -> io::Result<()> {
    let opening = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let held = match openat(here, name, opening, Mode::empty()) {
        Err(Errno::LOOP) if !geteuid().is_root() || fstat(here)?.st_uid == ROOT => {
            let itself = AtFlags::SYMLINK_NOFOLLOW;
            return Ok(chownat(here, name, Some(to.0), Some(to.1), itself)?);
        }
        held => held?,
    };
    if FileType::from_raw_mode(fstat(&held)?.st_mode) == FileType::Directory {
        for beneath in entries(&held)? {
            given_whole(&held, &beneath, to)?;
        }
    } else if !plain(&held)? {
        return Err(Unopened::Led.into());
    }
    Ok(fchown(&held, Some(to.0), Some(to.1))?)
}

/// The directory `at`, made with `mode`, and with every one missing above it where `parents`
/// says so; each made in the one held open before it.
///
/// # Errors
///
/// Where the platform refuses, a link stands on the way where none is followed, or, without
/// `parents`, something is there.
pub fn directory(at: &Path, parents: bool, mode: u32) -> io::Result<()> {
    if parents {
        reached(at, Some(mode)).map_err(|error| met(at, error))?;
    } else {
        let (here, name) = beside(at)?;
        fresh(&here, name, mode)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
