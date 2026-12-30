//! A file or a directory copied whole, each thing in it kept with its owner.

use std::fs::File;
use std::io;
use std::path::Path;

use crate::fs::{hand_over, owned, owner_only, private_directory, sync_directory};

/// Copy `from`, a file or a directory with everything in it, to `to`, where nothing stands
/// yet, each with the permissions and the owner it has, and all of it flushed to the disk, so
/// the original may go.
///
/// # Errors
///
/// Where anything in it is a link or neither a file nor a directory, cannot be read or
/// written, or cannot be given to its owner; what was copied by then stays at `to`.
pub fn copied(from: &Path, to: &Path) -> io::Result<()> {
    let found = std::fs::symlink_metadata(from)?;
    if found.is_dir() {
        private_directory(to, false)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copied(&entry.path(), &to.join(entry.file_name()))?;
        }
        std::fs::set_permissions(to, found.permissions())?;
        sync_directory(to)?;
    } else if found.is_file() {
        let mut options = File::options();
        options.write(true).create_new(true);
        let mut landed = owner_only(&mut options).open(to)?;
        io::copy(&mut File::open(from)?, &mut landed)?;
        std::fs::set_permissions(to, found.permissions())?;
        landed.sync_all()?;
    } else {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let whose = owned(&found).filter(|whose| {
        std::fs::symlink_metadata(to)
            .ok()
            .and_then(|landed| owned(&landed))
            .is_none_or(|landed| (landed.uid, landed.gid) != (whose.uid, whose.gid))
    });
    whose.map_or(Ok(()), |whose| hand_over(to, whose.uid, whose.gid))
}

#[cfg(test)]
mod tests;
