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
pub fn directory(at: &Path, parents: bool, mode: u32) -> io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(parents);
    with_mode(&mut builder, mode);
    builder.create(at)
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
fn with_mode(builder: &mut std::fs::DirBuilder, mode: u32) {
    use std::os::unix::fs::DirBuilderExt as _;
    builder.mode(mode);
}

#[cfg(not(unix))]
fn with_mode(_builder: &mut std::fs::DirBuilder, _mode: u32) {}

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

/// Flush everything written to this machine's disks, so what is renamed next is whole after a
/// power cut whoever wrote it; nothing where the platform offers no such call.
pub fn sync_everything() {
    #[cfg(unix)]
    rustix::fs::sync();
}

/// Flush the directory `at`, so a rename into it survives a power cut and not only the
/// bytes it moved; nothing where a directory cannot be opened to be flushed, and the
/// platform's own rename is what there is.
///
/// # Errors
///
/// Where the directory would not open or flush.
#[cfg(unix)]
pub fn sync_directory(at: &Path) -> io::Result<()> {
    File::open(at).and_then(|directory| directory.sync_all())
}

/// Flush the directory `at`, so a rename into it survives a power cut and not only the
/// bytes it moved; nothing where a directory cannot be opened to be flushed, and the
/// platform's own rename is what there is.
///
/// # Errors
///
/// Where the directory would not open or flush.
#[cfg(not(unix))]
pub fn sync_directory(_at: &Path) -> io::Result<()> {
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
    use std::io::Write as _;
    let (staging, mut file) = staged(at)?;
    let moved = file
        .write_all(bytes)
        .and_then(|()| set_mode(&file, OWNER_FILE))
        .and_then(|()| file.sync_all())
        .and_then(|()| std::fs::rename(&staging, at));
    if moved.is_err() {
        let _ = std::fs::remove_file(&staging);
        return moved;
    }
    let parent = at
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let _ = sync_directory(parent);
    Ok(())
}

/// The staging file beside `at`: its name cleared of whatever was there, and a file
/// created new under it.
fn staged(at: &Path) -> io::Result<(PathBuf, File)> {
    let mut name = at.file_name().unwrap_or_default().to_os_string();
    name.push(".writing");
    let staging = at.with_file_name(name);
    let _ = std::fs::remove_file(&staging);
    created(&staging).map(|file| (staging, file))
}

/// A file made new at `at`, owner-only from the moment it exists where the platform
/// tracks a file mode.
fn created(at: &Path) -> io::Result<File> {
    owner_only(OpenOptions::new().write(true).create_new(true)).open(at)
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

/// Whether a file is a plain file this process's user owns that nobody else may read or write.
#[cfg(unix)]
#[must_use]
pub fn owner_kept(meta: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    meta.is_file()
        && meta.uid() == rustix::process::geteuid().as_raw()
        && meta.mode() & PERMISSION_BITS & !OWNER_FILE == 0
}

/// Whether a file is a plain file this process's user owns that nobody else may read or write.
#[cfg(not(unix))]
#[must_use]
pub fn owner_kept(meta: &Metadata) -> bool {
    meta.is_file()
}

/// Give `at` to the user `uid` and the group `gid`, without following a link at it.
///
/// # Errors
///
/// Where the platform refuses the change.
#[cfg(unix)]
pub fn hand_over(at: &Path, uid: u32, gid: u32) -> io::Result<()> {
    std::os::unix::fs::lchown(at, Some(uid), Some(gid))
}

/// Nothing to hand over, where the platform names no owner.
///
/// # Errors
///
/// None.
#[cfg(not(unix))]
pub fn hand_over(_at: &Path, _uid: u32, _gid: u32) -> io::Result<()> {
    Ok(())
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

/// Whether something is mounted at the directory `at`, itself no link: it cannot be renamed
/// then.
#[must_use]
pub fn is_mount_point(at: &Path) -> bool {
    let on = |path: &Path| {
        std::fs::symlink_metadata(path)
            .ok()
            .and_then(|meta| volume(path, &meta))
    };
    is_mount_root(at)
        || at
            .parent()
            .is_some_and(|above| on(at).is_some() && on(at) != on(above))
}

/// Whether the kernel says that a mount begins at `at`, one of the same volume included.
#[cfg(target_os = "linux")]
fn is_mount_root(at: &Path) -> bool {
    use rustix::fs::{statx, AtFlags, StatxAttributes, StatxFlags, CWD};
    statx(CWD, at, AtFlags::SYMLINK_NOFOLLOW, StatxFlags::empty())
        .is_ok_and(|read| read.stx_attributes.contains(StatxAttributes::MOUNT_ROOT))
}

/// Nothing, where the platform does not say it of a directory.
#[cfg(not(target_os = "linux"))]
const fn is_mount_root(_at: &Path) -> bool {
    false
}

/// Whether this platform says that a file has an access list.
pub const SAYS_ACCESS_LISTS: bool = cfg!(target_os = "linux");

/// Whether the file or directory at `at` has an access list, one its new files begin with
/// included. A link has none.
#[cfg(target_os = "linux")]
#[must_use]
pub fn has_access_list(at: &Path) -> bool {
    ["system.posix_acl_access", "system.posix_acl_default"]
        .into_iter()
        .any(|list| rustix::fs::lgetxattr_query(at, list).is_ok_and(|size| size > 0))
}

/// Never, where the platform does not say it.
#[cfg(not(target_os = "linux"))]
#[must_use]
pub const fn has_access_list(_at: &Path) -> bool {
    false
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

#[cfg(windows)]
mod windows;

#[cfg(test)]
mod tests;
