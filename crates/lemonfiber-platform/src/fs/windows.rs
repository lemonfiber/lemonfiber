//! How Windows numbers a file: its volume's serial, its index on that volume and how many
//! names point at it, read through a handle and, for a path, through one opened for
//! nothing but that.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;

use winapi_util::file::{information, Information};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE,
};

/// What the file `file` holds is, as Windows numbers it.
pub(super) fn of_file(file: &File) -> io::Result<Information> {
    information(file)
}

/// What the file at `at` is, as Windows numbers it: the link itself where `link` says so,
/// otherwise what it leads to. Opened to read neither data nor attributes, sharing
/// everything, so no other holder of the file is refused while it is asked, and a
/// directory as readily as a file.
pub(super) fn of_path(at: &Path, link: bool) -> io::Result<Information> {
    let unfollowed = if link {
        FILE_FLAG_OPEN_REPARSE_POINT
    } else {
        0
    };
    let opened = OpenOptions::new()
        .access_mode(0)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | unfollowed)
        .open(at)?;
    information(&opened)
}
