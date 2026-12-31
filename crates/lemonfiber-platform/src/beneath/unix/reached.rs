//! How a directory is reached: one step at a time through the handle of the one above it.
//!
//! Beneath a directory of lemonfiber's own no link is followed, whoever writes. Elsewhere root
//! follows only a link of root's that nobody else can change, or one of somebody's that leads to
//! a directory of their own, and any other writer follows what the platform follows, since a
//! link leads them nowhere they could not go themselves.

use std::collections::VecDeque;
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io;
use std::os::unix::ffi::OsStringExt as _;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use rustix::fd::OwnedFd;
use rustix::fs::{
    fstat, mkdirat, openat, readlinkat, renameat, renameat_with, statat, unlinkat, AtFlags, Dir,
    FileType, Mode, OFlags, RawMode, RenameFlags, CWD,
};
use rustix::io::Errno;
use rustix::process::geteuid;

use super::super::unguessed;
use super::owning::{inherited, noted, ROOT};
use super::permitted;
use crate::fs::settled::{belongs, link_towards, unfollowed, way_to, Beneath};

/// The most links followed on one way.
const MOST_LINKS: usize = 40;

/// The bits that let somebody but its owner put a name in a directory.
pub(super) const OTHERS_WRITE: RawMode = 0o022;

/// The bit that keeps a name in a directory everybody writes to whoever put it there.
pub(super) const STICKY: RawMode = 0o1000;

/// How a directory is held to go through and to make in, which asks no more of it than
/// that its names may be reached: one that may be entered and not listed is held as well.
pub(super) fn passing() -> OFlags {
    let opening = OFlags::DIRECTORY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    #[cfg(any(target_os = "linux", target_os = "android"))]
    let opening = opening | OFlags::PATH;
    #[cfg(target_vendor = "apple")]
    let opening = opening | OFlags::from_bits_retain(0x4000_0000);
    opening
}

/// The directory `at`, held; made first, with each one missing above it, with the mode
/// `making` names, where it names one.
pub(super) fn reached(at: &Path, making: Option<u32>) -> rustix::io::Result<OwnedFd> {
    let at = if at.as_os_str().is_empty() {
        Path::new(".")
    } else {
        at
    };
    if let Some(way) = way_to(at) {
        let mut here = arrived(&way, making)?;
        for name in &way.rest {
            here = step(&here, name, making)?;
        }
        return Ok(here);
    }
    let whole = std::path::absolute(at).map_err(|_| Errno::INVAL)?;
    if geteuid().is_root() {
        return walked(&whole, making, true);
    }
    match (openat(CWD, at, passing(), Mode::empty()), making) {
        (Err(Errno::NOENT), Some(_)) => {}
        (held, _) => return held,
    }
    let above = whole.parent().ok_or(Errno::NOENT)?;
    let name = whole.file_name().ok_or(Errno::INVAL)?;
    step(&reached(above, making)?, name, making)
}

/// The directory of lemonfiber's own `way` goes through, reached from the top through no link.
///
/// One that has been there is never made again, since what it was on may only be away, and root
/// goes into none that belongs to somebody else than it did.
fn arrived(way: &Beneath, making: Option<u32>) -> rustix::io::Result<OwnedFd> {
    let here = walked(&way.real, making.filter(|_| !way.there), false)?;
    let owner = fstat(&here)?.st_uid;
    match way.owner {
        Some(was) if was != owner && geteuid().is_root() => Err(Errno::PERM),
        Some(_) => Ok(here),
        None => {
            belongs(&way.real, owner);
            Ok(here)
        }
    }
}

/// The directory `at`, a whole path, reached from the top, a link followed only where
/// `trusting` says so and [`trusted`] agrees.
fn walked(at: &Path, making: Option<u32>, trusting: bool) -> rustix::io::Result<OwnedFd> {
    let way = Way::gone(at, making, trusting, false)?;
    if way.left.is_empty() {
        Ok(way.here)
    } else {
        Err(Errno::NOENT)
    }
}

/// Where `at`, a whole path, is, as far as it is there: each link on the way that root may
/// follow followed, and the way to it said with none.
pub(crate) fn led(at: &Path) -> rustix::io::Result<PathBuf> {
    let way = Way::gone(at, None, true, false)?;
    if way.left.iter().any(|name| name == "..") {
        return Err(Errno::INVAL);
    }
    let top = PathBuf::from("/");
    Ok(way
        .gone
        .iter()
        .chain(&way.left)
        .fold(top, |at, name| at.join(name)))
}

/// How far a walk from the top came.
pub(super) struct Way {
    /// The directory it stands in.
    pub(super) here: OwnedFd,
    /// The names that lead there, none a link.
    gone: Vec<OsString>,
    /// The names it did not go, the first of them not there, or no directory.
    pub(super) left: VecDeque<OsString>,
}

impl Way {
    /// `at`, a whole path, gone from the top as root is led, as far as it is there: up to its
    /// last name where a file stands at it.
    pub(super) fn ended(at: &Path) -> rustix::io::Result<Self> {
        Self::gone(at, None, true, true)
    }

    /// `at` gone from the top, each directory missing on it made with the mode `making` names;
    /// where it names none, as far as the way is there.
    ///
    /// Once a link of somebody else's than root was followed, every directory after it is held
    /// to being root's or theirs, and the last one, and one another is made in, to being theirs.
    /// Where `ending` says so, the last name may be of no directory, and is left.
    fn gone(
        at: &Path,
        making: Option<u32>,
        trusting: bool,
        ending: bool,
    ) -> rustix::io::Result<Self> {
        let mut left = names(at);
        if making.is_some() && left.iter().any(|name| name == "..") {
            return Err(Errno::INVAL);
        }
        let top = || openat(CWD, "/", passing(), Mode::empty());
        let (mut here, mut gone) = (top()?, Vec::new());
        let (mut links, mut led_by) = (0, None);
        while let Some(name) = left.pop_front() {
            let found = match step(&here, &name, None) {
                Err(Errno::NOENT) if making.is_some() => {
                    held_to(&here, led_by, false)?;
                    step(&here, &name, making)
                }
                found => found,
            };
            match found {
                Ok(next) => {
                    here = next;
                    if name == ".." {
                        gone.pop();
                    } else {
                        gone.push(name);
                    }
                    held_to(&here, led_by, true)?;
                }
                Err(Errno::NOENT) if making.is_none() => {
                    left.push_front(name);
                    break;
                }
                Err(Errno::NOTDIR) if ending && left.is_empty() && !is_link(&here, &name)? => {
                    left.push_front(name);
                    break;
                }
                Err(Errno::LOOP | Errno::NOTDIR) if trusting && links < MOST_LINKS => {
                    let (to, whose) = trusted(&here, &name)?;
                    if whose != ROOT && led_by.is_some_and(|by| by != whose) {
                        return Err(Errno::LOOP);
                    }
                    led_by = led_by.or(Some(whose).filter(|whose| *whose != ROOT));
                    if to.is_absolute() {
                        (here, gone) = (top()?, Vec::new());
                    }
                    for name in names(&to).into_iter().rev() {
                        left.push_front(name);
                    }
                    links += 1;
                }
                Err(error) => return Err(error),
            }
        }
        held_to(&here, led_by, false)?;
        Ok(Self { here, gone, left })
    }
}

/// Whether a link stands at `name` in the directory `here`.
fn is_link(here: &OwnedFd, name: &OsStr) -> rustix::io::Result<bool> {
    let found = statat(here, name, AtFlags::SYMLINK_NOFOLLOW)?;
    Ok(FileType::from_raw_mode(found.st_mode) == FileType::Symlink)
}

/// `error`, met on the way to `at`, naming the link that stands there where one is why.
pub(super) fn met(at: &Path, error: Errno) -> io::Error {
    naming(at, error, unfollowed)
}

/// The same, `said` of that link.
pub(super) fn naming(at: &Path, error: Errno, said: fn(&Path) -> String) -> io::Error {
    let plain = io::Error::from(error);
    if !matches!(error, Errno::LOOP | Errno::NOTDIR) {
        return plain;
    }
    match link_towards(at) {
        Some(link) => io::Error::new(plain.kind(), said(&link)),
        None => plain,
    }
}

/// Refuse the directory `here` where a link of the user `by` led to it and it is not theirs,
/// or, only `passing` through it, not root's either.
fn held_to(here: &OwnedFd, by: Option<u32>, passing: bool) -> rustix::io::Result<()> {
    let Some(by) = by else {
        return Ok(());
    };
    let owner = fstat(here)?.st_uid;
    if owner == by || (passing && owner == ROOT) {
        Ok(())
    } else {
        Err(Errno::LOOP)
    }
}

/// The names `at` steps through.
fn names(at: &Path) -> VecDeque<OsString> {
    at.components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_os_string()),
            Component::ParentDir => Some(OsString::from("..")),
            _ => None,
        })
        .collect()
}

/// Where the link `name` in the directory `here` leads and whose it is, where it is root's or
/// belongs to whoever `here` does, and `here` is a directory nobody but root and that user can
/// change it in.
fn trusted(here: &OwnedFd, name: &OsStr) -> rustix::io::Result<(PathBuf, u32)> {
    let (link, directory) = (statat(here, name, AtFlags::SYMLINK_NOFOLLOW)?, fstat(here)?);
    let mode = directory.st_mode;
    let kept = mode & OTHERS_WRITE == 0 || mode & STICKY != 0;
    let whose = directory.st_uid == ROOT || directory.st_uid == link.st_uid;
    if FileType::from_raw_mode(link.st_mode) != FileType::Symlink || !whose || !kept {
        return Err(Errno::LOOP);
    }
    let to = readlinkat(here, name, Vec::new())?;
    Ok((
        PathBuf::from(OsString::from_vec(to.into_bytes())),
        link.st_uid,
    ))
}

/// The directory `name` in the one `here` holds, never through a link; made first as
/// [`fresh`] makes one, where it is not there and `making` names a mode.
pub(super) fn step(
    here: &OwnedFd,
    name: &OsStr,
    making: Option<u32>,
) -> rustix::io::Result<OwnedFd> {
    let open = || openat(here, name, passing() | OFlags::NOFOLLOW, Mode::empty());
    match (open(), making) {
        (Err(Errno::NOENT), Some(mode)) => {
            fresh(here, name, mode).or_else(|why| open().map_err(|_| why))
        }
        (held, _) => held,
    }
}

/// The directory `name` made new in the one `here` holds, with `mode`, and belonging to
/// whoever that one does where the writer is root.
///
/// In a directory of somebody else's root makes it under a name nobody can guess, holds it to
/// being empty, gives it away and only then puts it at its own name: whoever owns the directory
/// can put something else at a name they know between two steps.
pub(super) fn fresh(here: &OwnedFd, name: &OsStr, mode: u32) -> rustix::io::Result<OwnedFd> {
    if !geteuid().is_root() || fstat(here)?.st_uid == ROOT {
        mkdirat(here, name, permitted(mode))?;
        let held = openat(here, name, passing() | OFlags::NOFOLLOW, Mode::empty())?;
        noted(&held);
        return Ok(held);
    }
    unmade(here)?;
    let making = unguessed(MAKING);
    mkdirat(here, &making, permitted(mode))?;
    let placed = given(here, &making).and_then(|held| named(here, &making, name).map(|()| held));
    placed.inspect_err(|_| {
        let _ = unlinkat(here, &making, AtFlags::REMOVEDIR);
    })
}

/// What the name of a directory begins with until it is given away and put at its own.
const MAKING: &str = ".lemonfiber-making-";

/// How long after it was made such a directory is one a stopped run left.
const LEFT_AFTER: Duration = Duration::from_secs(60 * 60);

/// Take away each empty directory that a run stopped before it was put at its name left in the one
/// `here` holds.
fn unmade(here: &OwnedFd) -> rustix::io::Result<()> {
    let opening = OFlags::DIRECTORY | OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    for name in entries(here)? {
        let age = || {
            let held = openat(here, &name, opening | OFlags::NOFOLLOW, Mode::empty()).ok()?;
            let made = File::from(held).metadata().ok()?.modified().ok()?;
            made.elapsed().ok()
        };
        let ours = name.to_string_lossy().starts_with(MAKING);
        if ours && age().is_some_and(|age| age > LEFT_AFTER) {
            let _ = unlinkat(here, &name, AtFlags::REMOVEDIR);
        }
    }
    Ok(())
}

/// The empty directory `making` in the one `here` holds, given to whoever that one belongs to.
fn given(here: &OwnedFd, making: &OsStr) -> rustix::io::Result<OwnedFd> {
    let opening = OFlags::DIRECTORY | OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let made = openat(here, making, opening | OFlags::NOFOLLOW, Mode::empty())?;
    let empty = entries(&made)?.is_empty();
    empty.then_some(()).ok_or(Errno::NOTEMPTY)?;
    noted(&made);
    inherited(&made, here)?;
    Ok(made)
}

/// `making` moved to `name` in the directory `here`, over nothing where the volume can refuse
/// that, and otherwise over nothing but an empty directory.
fn named(here: &OwnedFd, making: &OsStr, name: &OsStr) -> rustix::io::Result<()> {
    let moved = renameat_with(here, making, here, name, RenameFlags::NOREPLACE);
    or_looked(moved, here, making, name)
}

/// `moved`, or, where it says that the volume cannot refuse to move over something, `making`
/// moved to `name` once nothing was seen there.
fn or_looked(
    moved: rustix::io::Result<()>,
    here: &OwnedFd,
    making: &OsStr,
    name: &OsStr,
) -> rustix::io::Result<()> {
    if !matches!(moved, Err(Errno::INVAL | Errno::NOSYS | Errno::NOTSUP)) {
        return moved;
    }
    match statat(here, name, AtFlags::SYMLINK_NOFOLLOW) {
        Err(Errno::NOENT) => renameat(here, making, here, name),
        found => found.and(Err(Errno::EXIST)),
    }
}

/// The names in the directory `held`, its own and the one above it left out.
pub(super) fn entries(held: &OwnedFd) -> rustix::io::Result<Vec<OsString>> {
    let opening = OFlags::DIRECTORY | OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let listed = openat(held, ".", opening, Mode::empty())?;
    let mut found = Vec::new();
    for entry in Dir::read_from(&listed)? {
        let name = entry?.file_name().to_bytes().to_vec();
        if !matches!(name.as_slice(), b"." | b"..") {
            found.push(OsString::from_vec(name));
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests;
