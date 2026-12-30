//! The file operations whose meaning differs from one platform to the next.
//!
//! Each is one call a caller makes the same way everywhere. Where Unix keeps a mode, an
//! owner, a change time or a flag that refuses a link and Windows does not, the answer
//! here is the nearest thing the platform has, or nothing, and the caller never asks
//! which it got.

use std::ffi::OsStr;
use std::fs::{File, Metadata, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

/// The mode of a file only its owner may read and write.
pub const OWNER_FILE: u32 = 0o600;

/// The mode of a directory only its owner may list, enter and write.
pub const OWNER_DIRECTORY: u32 = 0o700;

/// The mode of a file its owner writes and anybody may read.
pub const SHARED_FILE: u32 = 0o644;

/// The mode of a directory anybody may list, enter and write, before the umask.
pub const SHARED_DIRECTORY: u32 = 0o777;

/// The nine bits of a mode that decide who may read, write and traverse: none of
/// set-user, set-group or sticky, and none of the file-type bits above them.
pub const PERMISSION_BITS: u32 = 0o777;

/// Who owns a file and its mode, where the platform keeps both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owned {
    /// The owning user's id.
    pub uid: u32,
    /// The owning group's id.
    pub gid: u32,
    /// The whole mode, file-type bits included.
    pub mode: u32,
}

/// Which file a reading is of, and how many names point at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Numbered {
    /// The file's number on its volume: an inode on Unix, a file index on Windows.
    pub file: u64,
    /// How many names point at the file.
    pub links: u64,
}

/// Make the directory `at` with `mode`, and every one missing above it where `parents`
/// says so. The mode is set as each is created, so one already there is left as it
/// was; where the platform keeps no mode, an ordinary create.
///
/// # Errors
///
/// Where the platform refuses the create.
///
/// Where the writer is root, each belongs to whoever the directory it is made in does.
#[cfg(unix)]
pub fn directory(at: &Path, parents: bool, mode: u32) -> io::Result<()> {
    crate::beneath::directory(at, parents, mode)
}

/// Make the directory `at`, and every one missing above it where `parents` says so.
///
/// # Errors
///
/// Where the platform refuses the create, or the directory of lemonfiber's it lies beneath has
/// gone since this run began.
#[cfg(not(unix))]
pub fn directory(at: &Path, parents: bool, _mode: u32) -> io::Result<()> {
    if vanished(at) {
        return Err(io::ErrorKind::NotFound.into());
    }
    std::fs::DirBuilder::new().recursive(parents).create(at)
}

/// Make the directory `at` and every one missing above it, as [`directory`] makes one with
/// [`SHARED_DIRECTORY`].
///
/// # Errors
///
/// Where the platform refuses the create.
pub fn shared_directory(at: &Path) -> io::Result<()> {
    directory(at, true, SHARED_DIRECTORY)
}

/// Make the directory `at` private to its owner, as [`directory`] makes one with
/// [`OWNER_DIRECTORY`].
///
/// # Errors
///
/// Where the platform refuses the create.
pub fn private_directory(at: &Path, parents: bool) -> io::Result<()> {
    directory(at, parents, OWNER_DIRECTORY)
}

/// `options` making a file readable and writable by its owner alone where it creates
/// one, and unchanged where the platform keeps no mode.
pub fn owner_only(options: &mut OpenOptions) -> &mut OpenOptions {
    made_as(options, OWNER_FILE)
}

/// `options` refusing to open through a link at the last name of the path, and
/// unchanged where the platform has no flag for it.
pub fn unfollowed(options: &mut OpenOptions) -> &mut OpenOptions {
    flagged(options, false)
}

/// `options` refusing to open through a link at the last name of the path and refusing
/// to wait on a pipe put there, and unchanged where the platform has no flag for either.
pub fn unfollowed_unwaiting(options: &mut OpenOptions) -> &mut OpenOptions {
    flagged(options, true)
}

/// Whether the file `file` holds is the one `path` names, through any link on the way.
#[must_use]
pub fn same_file(file: &File, path: &Path) -> bool {
    same(file, path)
}

#[cfg(unix)]
fn made_as(options: &mut OpenOptions, mode: u32) -> &mut OpenOptions {
    use std::os::unix::fs::OpenOptionsExt as _;
    options.mode(mode)
}

#[cfg(not(unix))]
fn made_as(options: &mut OpenOptions, _mode: u32) -> &mut OpenOptions {
    options
}

#[cfg(unix)]
fn flagged(options: &mut OpenOptions, unwaiting: bool) -> &mut OpenOptions {
    use std::os::unix::fs::OpenOptionsExt as _;
    let waiting = if unwaiting { libc::O_NONBLOCK } else { 0 };
    options.custom_flags(libc::O_NOFOLLOW | waiting)
}

#[cfg(not(unix))]
fn flagged(options: &mut OpenOptions, _unwaiting: bool) -> &mut OpenOptions {
    options
}

/// Hold the file `file` holds to `mode`, through its handle; nothing where the platform
/// keeps no mode.
///
/// # Errors
///
/// Where the platform refuses the change.
#[cfg(unix)]
pub fn set_mode(file: &File, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    file.set_permissions(std::fs::Permissions::from_mode(mode))
}

/// Hold the file `file` holds to `mode`, through its handle; nothing where the platform
/// keeps no mode.
///
/// # Errors
///
/// Where the platform refuses the change.
#[cfg(not(unix))]
pub fn set_mode(_file: &File, _mode: u32) -> io::Result<()> {
    Ok(())
}

/// Give `at` `mode`, by its name; nothing where the platform keeps no mode.
///
/// # Errors
///
/// Where the platform refuses the change.
#[cfg(unix)]
pub fn set_mode_at(at: &Path, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(at, std::fs::Permissions::from_mode(mode))
}

/// Give `at` `mode`, by its name; nothing where the platform keeps no mode.
///
/// # Errors
///
/// Where the platform refuses the change.
#[cfg(not(unix))]
pub fn set_mode_at(_at: &Path, _mode: u32) -> io::Result<()> {
    Ok(())
}

/// Write `bytes` whole beside `at` and move them into place, owner-only, or leave `at` as
/// it was.
///
/// Never written in place: a file truncated and then refused the rest of its bytes by a
/// full disk or a stop part-way is gone. So the bytes go to a staging file beside `at`,
/// are flushed to the disk, and only then renamed over `at`, which the filesystem does in
/// one step: a reader sees the old file or the new one and never a part of either. The
/// directory is then flushed, so the rename survives a power cut too; a flush that fails
/// is not the write's failure, because the file is in place and reads back whole. A write
/// that fails removes its staging file.
///
/// Nothing here goes through a name somebody else could have put something at. Whatever
/// is at the staging name is unlinked first, which removes a link rather than following
/// it, and the staging file is then created new, which the kernel refuses through a link
/// or over anything already there. It is made owner-only through its own handle rather
/// than by its name. The rename replaces what was at `at` rather than writing through it,
/// so a link there is replaced rather than followed.
///
/// The staging name is the file's own with `.writing` after it, beside it because a
/// rename is one step only within one filesystem. Whoever can write the directory can
/// therefore make the write fail, by keeping something at that name that will not be
/// unlinked; nothing outside the directory is ever followed, emptied or changed.
///
/// # Errors
///
/// Where the staging file cannot be created, written or flushed, or not moved into place.
pub fn write_owner_only(at: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut staging = at.file_name().unwrap_or_default().to_os_string();
    staging.push(".writing");
    staged(at, &staging, bytes)
}

/// `bytes` written owner-only as `staging` beside `at` and moved into place.
#[cfg(unix)]
fn staged(at: &Path, staging: &OsStr, bytes: &[u8]) -> io::Result<()> {
    crate::beneath::written(at, staging, bytes, OWNER_FILE)
}

/// `bytes` written owner-only as `staging` beside `at` and moved into place.
#[cfg(not(unix))]
fn staged(at: &Path, staging: &OsStr, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write as _;
    let staging = at.with_file_name(staging);
    let _ = std::fs::remove_file(&staging);
    let mut file = created(&staging, OWNER_FILE)?;
    let moved = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| std::fs::rename(&staging, at));
    if moved.is_err() {
        let _ = std::fs::remove_file(&staging);
    }
    moved
}

/// Write `bytes` at `at`, anybody's to read, over what is there or in a file made there, opened
/// as [`opened`] opens it.
///
/// # Errors
///
/// Where the file cannot be made or written, or [`opened`] refuses it.
pub fn write_shared(at: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write as _;
    let mut file = opened(at, SHARED_FILE, false)?;
    file.set_len(0)?;
    file.write_all(bytes)
}

/// The file `at`, opened to read and to write, each write at its end where `appending` says so;
/// made with `mode` where nothing is there, belonging then to whoever its directory does where
/// the writer is root.
///
/// # Errors
///
/// Where a link or anything but a plain file stands at its name, where the writer is root and
/// another name leads to it, or where the platform refuses.
#[cfg(unix)]
pub fn opened(at: &Path, mode: u32, appending: bool) -> io::Result<File> {
    crate::beneath::opened(at, mode, appending)
}

/// The file `at`, opened to read and to write, each write at its end where `appending` says so;
/// made where nothing is there.
///
/// # Errors
///
/// Where a link or anything but a plain file stands at its name, or the platform refuses.
#[cfg(not(unix))]
pub fn opened(at: &Path, _mode: u32, appending: bool) -> io::Result<File> {
    let linked = || std::fs::symlink_metadata(at).is_ok_and(|found| !found.is_file());
    let refused = || io::Error::other("a link or something other than a plain file is there");
    if linked() {
        return Err(refused());
    }
    let mut options = OpenOptions::new();
    options.read(true).create(true);
    if appending {
        options.append(true);
    } else {
        options.write(true).truncate(false);
    }
    let file = options.open(at)?;
    if linked() {
        return Err(refused());
    }
    Ok(file)
}

/// The file `at`, made new with `mode` from the moment it exists, refusing whatever stands
/// at its name, a link included. Where the writer is root, it belongs to whoever the
/// directory it is in does.
///
/// # Errors
///
/// Where something is there or the platform refuses.
#[cfg(unix)]
pub fn created(at: &Path, mode: u32) -> io::Result<File> {
    crate::beneath::begun(at, mode)
}

/// The file `at`, made new, refusing whatever stands at its name.
///
/// # Errors
///
/// Where something is there or the platform refuses.
#[cfg(not(unix))]
pub fn created(at: &Path, _mode: u32) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(at)
}

/// When the file `meta` reads last changed, in nanoseconds since the epoch: its change
/// time, which moves on a write and on a change of mode or owner alike.
#[cfg(unix)]
#[must_use]
pub fn changed(meta: &Metadata) -> Option<u128> {
    use std::os::unix::fs::MetadataExt as _;
    let seconds = u128::try_from(meta.ctime()).ok()?;
    let nanos = u128::try_from(meta.ctime_nsec()).ok()?;
    Some(seconds * 1_000_000_000 + nanos)
}

/// When the file `meta` reads was last written, in nanoseconds since the epoch, where
/// the platform keeps no change time.
#[cfg(not(unix))]
#[must_use]
pub fn changed(meta: &Metadata) -> Option<u128> {
    let written = meta.modified().ok()?;
    Some(
        written
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos(),
    )
}

/// Who owns the file `meta` reads, and its mode.
#[cfg(unix)]
#[must_use]
pub fn owned(meta: &Metadata) -> Option<Owned> {
    use std::os::unix::fs::MetadataExt as _;
    Some(Owned {
        uid: meta.uid(),
        gid: meta.gid(),
        mode: meta.mode(),
    })
}

/// Nobody, where the platform names no owner in the terms Unix does.
#[cfg(not(unix))]
#[must_use]
pub fn owned(_meta: &Metadata) -> Option<Owned> {
    None
}

/// Whether the file `at`, read as `meta`, is a plain file of whoever this process makes one for
/// there, which nobody else may read or write: its own user, or, where that is root, whoever the
/// directory it is in belongs to.
#[cfg(unix)]
#[must_use]
pub fn owner_kept(at: &Path, meta: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    let writer = rustix::process::geteuid().as_raw();
    let directory = at.parent().and_then(|above| std::fs::metadata(above).ok());
    let made_for = writer == 0 && directory.is_some_and(|above| above.uid() == meta.uid());
    meta.is_file()
        && (meta.uid() == writer || made_for)
        && meta.mode() & PERMISSION_BITS & !OWNER_FILE == 0
}

/// Whether the file `at`, read as `meta`, is a plain file.
#[cfg(not(unix))]
#[must_use]
pub fn owner_kept(_at: &Path, meta: &Metadata) -> bool {
    meta.is_file()
}

/// The volume the file at `at`, read as `meta`, sits on, as its device number: the number
/// that changes when the same path resolves to a different mount.
#[cfg(unix)]
#[must_use]
pub fn volume(_at: &Path, meta: &Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt as _;
    Some(meta.dev())
}

/// The volume the file at `at`, read as `meta`, sits on, as its serial number: the number
/// that changes when the same path resolves to a different volume. Nothing where the file
/// cannot be asked, which says nothing about whether the volume is still there.
#[cfg(windows)]
#[must_use]
pub fn volume(at: &Path, meta: &Metadata) -> Option<u64> {
    windows::of_path(at, meta.file_type().is_symlink())
        .ok()
        .map(|read| read.volume_serial_number())
}

/// The volume, where there is no number to read: every present path reads as the same
/// one, so a watch notices a path disappearing but not a mount being swapped beneath it.
#[cfg(not(any(unix, windows)))]
#[must_use]
pub fn volume(_at: &Path, _meta: &Metadata) -> Option<u64> {
    Some(0)
}

/// The file at `at`, read as `meta`, as Unix numbers it: its inode and how many names
/// point at it.
#[cfg(unix)]
#[must_use]
pub fn numbered(_at: &Path, meta: &Metadata) -> Numbered {
    use std::os::unix::fs::MetadataExt as _;
    Numbered {
        file: meta.ino(),
        links: meta.nlink(),
    }
}

/// The file at `at`, read as `meta`, as Windows numbers it: its file index and how many
/// names point at it, of the link itself where `meta` reads a link.
///
/// A file that cannot be asked leaves nothing to compare, which the caller reads as being
/// unable to confirm a link rather than as a failure to make one.
#[cfg(windows)]
#[must_use]
pub fn numbered(at: &Path, meta: &Metadata) -> Numbered {
    windows::of_path(at, meta.file_type().is_symlink()).map_or(
        Numbered { file: 0, links: 0 },
        |read| Numbered {
            file: read.file_index(),
            links: read.number_of_links(),
        },
    )
}

#[cfg(unix)]
fn same(file: &File, path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    match (file.metadata(), std::fs::metadata(path)) {
        (Ok(one), Ok(other)) => one.dev() == other.dev() && one.ino() == other.ino(),
        _ => false,
    }
}

#[cfg(windows)]
fn same(file: &File, path: &Path) -> bool {
    match (windows::of_file(file), windows::of_path(path, false)) {
        (Ok(one), Ok(other)) => {
            one.volume_serial_number() == other.volume_serial_number()
                && one.file_index() == other.file_index()
        }
        _ => false,
    }
}

#[cfg(not(any(unix, windows)))]
fn same(file: &File, path: &Path) -> bool {
    match (file.metadata(), std::fs::metadata(path)) {
        (Ok(one), Ok(other)) => one.len() == other.len(),
        _ => false,
    }
}

/// Make a link at `link` to the directory `original`.
///
/// # Errors
///
/// Where the platform refuses the link, or keeps none.
#[cfg(unix)]
pub fn link_directory(original: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(original, link)
}

/// Make a link at `link` to the directory `original`.
///
/// # Errors
///
/// Where the platform refuses the link, or keeps none.
#[cfg(not(unix))]
pub fn link_directory(_original: &Path, _link: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// The plain files beneath the directory `root`, each by its path within it, in no set
/// order: every file reached from `root` through directories alone, with no link at any
/// step and none at the file, leaving out each name `left_out` says to and everything
/// beneath one.
///
/// A file is named only as its directory lists it, so a spelling the platform would
/// also resolve to it, such as a short name or the same name in another case, is not
/// one of these.
///
/// # Errors
///
/// Where `root` or a directory beneath it cannot be listed.
pub fn plain_files(root: &Path, left_out: fn(&OsStr) -> bool) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut directories = vec![PathBuf::new()];
    while let Some(within) = directories.pop() {
        for entry in std::fs::read_dir(root.join(&within))? {
            let entry = entry?;
            let name = entry.file_name();
            if left_out(&name) {
                continue;
            }
            let kind = entry.file_type()?;
            if kind.is_dir() {
                directories.push(within.join(name));
            } else if kind.is_file() {
                files.push(within.join(name));
            }
        }
    }
    Ok(files)
}

mod roots;
pub(crate) mod settled;
mod taking;
pub use roots::{left_by_root, Left, Looked};
pub use settled::{beneath_a_root, settle_root, vanished};
pub use taking::{hand_over, remove_directory, remove_file, remove_whole, renamed};
#[cfg(windows)]
mod windows;

#[cfg(test)]
mod tests;
