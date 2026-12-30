//! Taking away, moving and giving away what is in a directory, through the handle of that
//! directory where the platform has one.

use std::io;
use std::path::Path;

/// Take away the file or the link `at`, through the handle of the directory it is in.
///
/// # Errors
///
/// Where it is not there, or the platform refuses.
#[cfg(unix)]
pub fn remove_file(at: impl AsRef<Path>) -> io::Result<()> {
    crate::beneath::unlinked(at.as_ref())
}

/// Take away the file or the link `at`.
///
/// # Errors
///
/// Where it is not there, or the platform refuses.
#[cfg(not(unix))]
pub fn remove_file(at: impl AsRef<Path>) -> io::Result<()> {
    std::fs::remove_file(at)
}

/// Take away the directory `at`, which holds nothing, through the handle of the one it is in.
///
/// # Errors
///
/// Where it is not there or holds something, or the platform refuses.
#[cfg(unix)]
pub fn remove_directory(at: impl AsRef<Path>) -> io::Result<()> {
    crate::beneath::emptied(at.as_ref())
}

/// Take away the directory `at`, which holds nothing.
///
/// # Errors
///
/// Where it is not there or holds something, or the platform refuses.
#[cfg(not(unix))]
pub fn remove_directory(at: impl AsRef<Path>) -> io::Result<()> {
    std::fs::remove_dir(at)
}

/// Take away what stands at `at` with all it holds, through the handle of the directory it is
/// in and no link followed; nothing where nothing stands there.
///
/// # Errors
///
/// Where something of it cannot be taken away.
#[cfg(unix)]
pub fn remove_whole(at: impl AsRef<Path>) -> io::Result<()> {
    crate::beneath::taken_away(at.as_ref())
}

/// Take away what stands at `at` with all it holds; nothing where nothing stands there.
///
/// # Errors
///
/// Where something of it cannot be taken away.
#[cfg(not(unix))]
pub fn remove_whole(at: impl AsRef<Path>) -> io::Result<()> {
    let at = at.as_ref();
    match std::fs::symlink_metadata(at) {
        Ok(found) if found.is_dir() => std::fs::remove_dir_all(at),
        Ok(_) => std::fs::remove_file(at),
        Err(_) => Ok(()),
    }
}

/// Move `from` over `to` in the directory both are in, through its handle.
///
/// # Errors
///
/// Where they are not in one directory, or the platform refuses.
#[cfg(unix)]
pub fn renamed(from: &Path, to: &Path) -> io::Result<()> {
    crate::beneath::renamed(from, to)
}

/// Move `from` over `to`.
///
/// # Errors
///
/// Where the platform refuses.
#[cfg(not(unix))]
pub fn renamed(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::rename(from, to)
}

/// Give `at` to the user `uid` and the group `gid` with all it holds, each through its own
/// handle, no link followed, and `at` itself last.
///
/// # Errors
///
/// Where the platform refuses the change, or another name leads to a file of it.
#[cfg(unix)]
pub fn hand_over(at: &Path, uid: u32, gid: u32) -> io::Result<()> {
    crate::beneath::given_over(at, uid, gid)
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
