//! Whose what root makes beneath a directory is: whoever the directory belongs to, and
//! never root's own where that is somebody else, given through the handle of what was made
//! and never by its name.

use std::path::Path;

use rustix::fd::{AsFd, OwnedFd};
use rustix::fs::{fchown, fstat, openat, statat, AtFlags, FileType, Gid, Mode, OFlags, Stat, Uid};
use rustix::io::Errno;
use rustix::process::geteuid;

use super::super::{Kept, Refusal};
use super::walked;

/// The user id of root.
pub(super) const ROOT: u32 = 0;

/// `held` given to whoever the directory `here` it is in belongs to, where the writer is
/// root and [`heir`] names one, through the handle of each.
pub(super) fn inherited(held: impl AsFd, here: impl AsFd) -> rustix::io::Result<()> {
    let root = geteuid().is_root();
    let to = root.then(|| goes_to(&held, here)).transpose()?.flatten();
    to.map_or(Ok(()), |to| given(held, to))
}

/// The user and group [`heir`] names for `held` lying in the directory `here`.
fn goes_to(held: impl AsFd, here: impl AsFd) -> rustix::io::Result<Option<(u32, u32)>> {
    Ok(heir(&fstat(held)?, &fstat(here)?))
}

/// The user and group `held` goes to for lying in `directory`: the directory's, where it is
/// root's own as [`handable`] says and the directory somebody else's.
fn heir(held: &Stat, directory: &Stat) -> Option<(u32, u32)> {
    (handable(held) && directory.st_uid != ROOT).then_some((directory.st_uid, directory.st_gid))
}

/// Whether `held` is root's and a directory, or a plain file no other name leads to.
fn handable(held: &Stat) -> bool {
    held.st_uid == ROOT
        && match FileType::from_raw_mode(held.st_mode) {
            FileType::Directory => true,
            FileType::RegularFile => held.st_nlink == 1,
            _ => false,
        }
}

/// `held` given to `uid` and `gid`.
fn given(held: impl AsFd, (uid, gid): (u32, u32)) -> rustix::io::Result<()> {
    fchown(held, Some(Uid::from_raw(uid)), Some(Gid::from_raw(gid)))
}

/// Whether the writer is root and `path` beneath `within` root's to hand over: a directory,
/// or a plain file no other name leads to, reached through no link.
#[must_use]
pub fn rooted(path: &Path, within: &Path) -> bool {
    geteuid().is_root() && matches!(handing(path, within), Ok(Some(_)))
}

/// `path`, beneath `within`, given to `uid` and `gid` where it is [`rooted`], through a
/// handle opened through no link; nothing of what is in it is given.
///
/// # Errors
///
/// [`Refusal::Escaped`] where the writer is root and a link stands at its name; the
/// platform's words where a step or the change is refused otherwise.
pub fn handed(path: &Path, within: &Path, uid: u32, gid: u32) -> Result<(), Refusal> {
    let root = geteuid().is_root();
    let held = root.then(|| handing(path, within)).transpose()?.flatten();
    held.map_or(Ok(()), |held| hand(path, &held, (uid, gid)))
}

/// `held`, which `path` names, given to `to`.
fn hand(path: &Path, held: &OwnedFd, to: (u32, u32)) -> Result<(), Refusal> {
    given(held, to).map_err(|error| {
        let (path, (uid, gid)) = (path.display(), to);
        Refusal::Said(format!("{path} was not handed to {uid}:{gid}: {error}"))
    })
}

/// `path` beneath `within`, opened through no link, where it is root's to hand over as
/// [`handable`] says; nothing where it is not there or is not.
fn handing(path: &Path, within: &Path) -> Result<Option<OwnedFd>, Refusal> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(Refusal::Escaped);
    };
    let Some(here) = walked(parent, within, Kept::SHARED, false)? else {
        return Ok(None);
    };
    let refused = |error: Errno| match error {
        Errno::LOOP => Refusal::Escaped,
        error => Refusal::Said(format!("{} was not opened: {error}", path.display())),
    };
    let found = match statat(&here, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(found) => found,
        Err(Errno::NOENT) => return Ok(None),
        Err(error) => return Err(refused(error)),
    };
    if FileType::from_raw_mode(found.st_mode) == FileType::Symlink {
        return Err(Refusal::Escaped);
    }
    if !handable(&found) {
        return Ok(None);
    }
    let opening = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let held = openat(&here, name, opening, Mode::empty()).map_err(refused)?;
    let still = fstat(&held).map_err(refused)?;
    Ok(handable(&still).then_some(held))
}

/// Whether a directory of `held`'s is the writer's own: `writer`'s, or, where that is root,
/// of `whose`, who the directory it lies beneath belongs to.
pub(super) const fn own(held: u32, writer: u32, whose: u32) -> bool {
    held == writer || (writer == ROOT && held == whose)
}

#[cfg(test)]
mod tests;
