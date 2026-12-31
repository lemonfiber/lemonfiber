//! Whose what root makes beneath a directory is: whoever the directory belongs to, and
//! never root's own where that is somebody else, given through the handle of what was made
//! and never by its name.

use std::collections::BTreeSet;
use std::fs::File;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

use rustix::fd::{AsFd, BorrowedFd, OwnedFd};
use rustix::fs::{
    fchown, fstat, openat, statat, AtFlags, FileType, Gid, Mode, OFlags, Stat, Uid, CWD,
};
use rustix::io::Errno;
use rustix::process::geteuid;

use super::super::{Kept, Refusal};
use super::reached::{led, OTHERS_WRITE, STICKY};
use super::walked;
use crate::fs::beneath_a_root;
use crate::fs::settled::belongs;

/// The user id of root.
pub(super) const ROOT: u32 = 0;

/// `held` given to whoever the directory `here` it is in belongs to, where the writer is
/// root and [`heir`] names one, through the handle of each.
pub(super) fn inherited(held: impl AsFd, here: impl AsFd) -> rustix::io::Result<()> {
    let to = goes_to(&held, here)?;
    passed_on(held.as_fd(), geteuid().is_root().then_some(to).flatten())
}

/// `held` given to `to`, and left as it is where that is nobody.
fn passed_on(held: BorrowedFd<'_>, to: Option<(u32, u32)>) -> rustix::io::Result<()> {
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

/// What tells one file from any other there is or was: its device, its inode, and when it was
/// made, since an inode is given out again once its file is gone.
type Identity = (u64, u64, SystemTime);

/// Everything root made in this run.
static MADE: Mutex<BTreeSet<Identity>> = Mutex::new(BTreeSet::new());

/// What tells `held` from any other file; nothing where the volume keeps no time of making.
fn identity(held: BorrowedFd<'_>) -> Option<Identity> {
    let held = File::from(held.try_clone_to_owned().ok()?)
        .metadata()
        .ok()?;
    Some((held.dev(), held.ino(), held.created().ok()?))
}

/// Keep that this run made `held`, where the writer is root.
pub(super) fn noted(held: impl AsFd) {
    if !geteuid().is_root() {
        return;
    }
    if let Some(found) = identity(held.as_fd()) {
        MADE.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(found);
    }
}

/// Whether root gives `held` away on the word of `record`: this run made it, or nobody but root
/// can change what `record` says.
fn vouched(held: &OwnedFd, record: &Path) -> bool {
    made(held.as_fd()) || roots_alone(record)
}

/// Whether root made `held` in this run.
pub(super) fn made(held: BorrowedFd<'_>) -> bool {
    identity(held).is_some_and(|found| {
        MADE.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(&found)
    })
}

/// Where files that are taken away again are made: the system's directory for them, and for
/// root `/tmp` where somebody else could change what that one leads to.
#[must_use]
pub fn temporary() -> PathBuf {
    kept_from_others(std::env::temp_dir(), geteuid().is_root())
}

/// `named`, or `/tmp` where `root` asks and somebody else could change what it leads to.
fn kept_from_others(named: PathBuf, root: bool) -> PathBuf {
    if root && !roots_alone(&named) {
        return PathBuf::from("/tmp");
    }
    named
}

/// Whether nobody but root can change the file `record` or put another in its place, where it is
/// there and where it is not.
fn roots_alone(record: &Path) -> bool {
    let Ok(record) = std::path::absolute(record) else {
        return false;
    };
    let (Some(above), Some(name)) = (record.parent(), record.file_name()) else {
        return false;
    };
    let Ok(real) = led(above) else {
        return false;
    };
    let kept = |at: &Path| match statat(CWD, at, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(found) => {
            let kind = FileType::from_raw_mode(found.st_mode);
            let shared = found.st_mode & OTHERS_WRITE != 0;
            let sticky = kind == FileType::Directory && found.st_mode & STICKY != 0;
            found.st_uid == ROOT && kind != FileType::Symlink && (!shared || sticky)
        }
        Err(why) => why == Errno::NOENT,
    };
    real.join(name).ancestors().all(kept)
}

/// Whether the writer is root and `path` beneath `within` root's to hand over on the word of
/// `record`: a directory, or a plain file no other name leads to, reached through no link, that
/// this run made or that a record nobody but root can change names.
#[must_use]
pub fn rooted(path: &Path, within: &Path, record: &Path) -> bool {
    geteuid().is_root() && matches!(handing(path, within), Ok(Some(held)) if vouched(&held, record))
}

/// `path`, beneath `within`, given to `uid` and `gid` where it is [`rooted`], through a
/// handle opened through no link; nothing of what is in it is given.
///
/// # Errors
///
/// [`Refusal::Escaped`] where the writer is root and a link stands at its name; the
/// platform's words where a step or the change is refused otherwise.
pub fn handed(path: &Path, within: &Path, record: &Path, to: (u32, u32)) -> Result<(), Refusal> {
    handed_by(geteuid().is_root(), (path, within, record), to)
}

/// [`handed`], by root where `root` says so and by nobody who may otherwise.
fn handed_by(
    root: bool,
    (path, within, record): (&Path, &Path, &Path),
    to: (u32, u32),
) -> Result<(), Refusal> {
    if !root {
        return Ok(());
    }
    let held = handing(path, within)?.filter(|held| vouched(held, record));
    held.map_or(Ok(()), |held| hand(path, &held, to))
}

/// `held`, which `path` names, given to `to`.
fn hand(path: &Path, held: &OwnedFd, to: (u32, u32)) -> Result<(), Refusal> {
    given(held, to).map_err(|error| {
        let (path, (uid, gid)) = (path.display(), to);
        Refusal::Said(format!("{path} was not handed to {uid}:{gid}: {error}"))
    })?;
    if let Some(real) = beneath_a_root(path) {
        belongs(&real, to.0);
    }
    Ok(())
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
    let found = match statat(&here, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(found) => found,
        Err(Errno::NOENT) => return Ok(None),
        Err(error) => return Err(unopened(path, error)),
    };
    if FileType::from_raw_mode(found.st_mode) == FileType::Symlink {
        return Err(Refusal::Escaped);
    }
    if !handable(&found) {
        return Ok(None);
    }
    let opening = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let held = openat(&here, name, opening, Mode::empty());
    match held.and_then(|held| fstat(&held).map(|still| (held, still))) {
        Ok((held, still)) => Ok(handable(&still).then_some(held)),
        Err(error) => Err(unopened(path, error)),
    }
}

/// Why `path` was not opened: what a link at its name was refused with is an escape, and
/// anything else is said in the platform's words.
fn unopened(path: &Path, error: Errno) -> Refusal {
    match error {
        Errno::LOOP => Refusal::Escaped,
        error => Refusal::Said(format!("{} was not opened: {error}", path.display())),
    }
}

/// Whether a directory of `held`'s is the writer's own: `writer`'s, or, where that is root,
/// of `whose`, who the directory it lies beneath belongs to.
pub(super) const fn own(held: u32, writer: u32, whose: u32) -> bool {
    held == writer || (writer == ROOT && held == whose)
}

#[cfg(test)]
mod tests;
