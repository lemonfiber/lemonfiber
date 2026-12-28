//! What is made at a path of its own: new, through the handle of the directory it is in and
//! never through a link, and belonging to whoever that directory does where the writer is
//! root.

use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Write as _};
use std::os::unix::fs::MetadataExt as _;
use std::path::Path;

use rustix::fd::OwnedFd;
use rustix::fs::{fstat, fsync, mkdirat, openat, renameat, unlinkat, AtFlags, Mode, OFlags, CWD};
use rustix::process::geteuid;

use super::owning::{inherited, ROOT};
use super::{opening, permitted, stepped};

/// Why root writes over nothing but a plain file with one name in somebody else's directory.
const LED: &str = "it is no plain file, or another name leads to it as well";

/// The directory `at` is in, held open, and the name it has there.
fn beside(at: &Path) -> io::Result<(OwnedFd, &OsStr)> {
    let name = at.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    Ok((held(at.parent().unwrap_or(at))?, name))
}

/// The directory `at` held open, the one the process stands in where it names none.
fn held(at: &Path) -> rustix::io::Result<OwnedFd> {
    let at = if at.as_os_str().is_empty() {
        Path::new(".")
    } else {
        at
    };
    openat(CWD, at, opening(), Mode::empty())
}

/// The file `name` in the directory `here`, made new with `mode` and given to whoever the
/// directory belongs to; taken away again where it cannot be.
pub(super) fn new(here: &OwnedFd, name: &OsStr, mode: u32) -> rustix::io::Result<File> {
    let flags = OFlags::RDWR
        | OFlags::CREATE
        | OFlags::EXCL
        | OFlags::NOFOLLOW
        | OFlags::NONBLOCK
        | OFlags::CLOEXEC;
    let file = openat(here, name, flags, permitted(mode))?;
    inherited(&file, here).inspect_err(|_| {
        let _ = unlinkat(here, name, AtFlags::empty());
    })?;
    Ok(File::from(file))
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
    let mut file = new(here, staging, mode)?;
    file.write_all(contents)
        .and_then(|()| file.sync_all())
        .and_then(|()| renameat(here, staging, here, name).map_err(io::Error::from))
        .inspect_err(|_| {
            let _ = unlinkat(here, staging, AtFlags::empty());
        })?;
    let _ = fsync(here);
    Ok(())
}

/// The file `at`, made new with `mode`.
///
/// # Errors
///
/// Where anything stands at its name, a link included, or the platform refuses.
pub fn created(at: &Path, mode: u32) -> io::Result<File> {
    let (here, name) = beside(at)?;
    Ok(new(&here, name, mode)?)
}

/// `contents` written over the file `at`: where the writer is root and the directory it is in
/// somebody else's, as [`plainly`] writes; and otherwise as any file is.
///
/// # Errors
///
/// Where the file cannot be written, or [`plainly`] refuses it.
pub fn over(at: &Path, contents: &[u8]) -> io::Result<()> {
    let (here, name) = beside(at)?;
    let led = geteuid().is_root() && fstat(&here)?.st_uid != ROOT;
    let done = led.then(|| plainly(&here, name, contents));
    done.unwrap_or_else(|| std::fs::write(at, contents))
}

/// `contents` written over the plain file `name` in the directory `here`, which no link and no
/// other name leads elsewhere from.
fn plainly(here: &OwnedFd, name: &OsStr, contents: &[u8]) -> io::Result<()> {
    let flags = OFlags::WRONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let mut file = File::from(openat(here, name, flags, Mode::empty())?);
    let found = file.metadata()?;
    if !found.is_file() || found.nlink() != 1 {
        return Err(io::Error::other(LED));
    }
    file.set_len(0)?;
    file.write_all(contents)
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

/// The directory `at`, made with `mode`, and with every one missing above it where `parents`
/// says so; each made in the one held open before it.
///
/// # Errors
///
/// Where the platform refuses, a link is put on the way as it is made, or, without
/// `parents`, something is there.
pub fn directory(at: &Path, parents: bool, mode: u32) -> io::Result<()> {
    if !parents {
        let (here, name) = beside(at)?;
        mkdirat(&here, name, permitted(mode))?;
        stepped(&here, name, opening(), None).and_then(|made| inherited(&made, &here))?;
        return Ok(());
    }
    let missing: Vec<&Path> = at
        .ancestors()
        .take_while(|step| !step.as_os_str().is_empty() && std::fs::symlink_metadata(step).is_err())
        .collect();
    let Some(first) = missing.last() else {
        let there = at.as_os_str().is_empty() || at.is_dir();
        return there
            .then_some(())
            .ok_or_else(|| io::ErrorKind::AlreadyExists.into());
    };
    let mut here = beside(first)?.0;
    for step in missing.iter().rev() {
        let name = step.file_name().ok_or(io::ErrorKind::InvalidInput)?;
        here = stepped(&here, name, opening(), Some(mode))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
