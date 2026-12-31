use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::Duration;

use lemonfiber_platform::fs;

const SUFFIX: &str = ".lock";

/// How long one look at a lock leaves another to be over.
const LOOKED: Duration = Duration::from_millis(5);

#[derive(Debug)]
pub(crate) struct Hold(File);

impl Hold {
    pub(crate) fn taken(path: &Path) -> std::io::Result<Self> {
        let file = held_at(&beside(path))?;
        file.lock()?;
        Ok(Self(file))
    }

    pub(crate) fn tried(at: &Path) -> Option<Self> {
        let file = held_at(at).ok()?;
        file.try_lock().ok()?;
        Some(Self(file))
    }

    pub(crate) fn shared(at: &Path) -> Option<Self> {
        let file = held_at(at).ok()?;
        file.lock_shared().ok()?;
        Some(Self(file))
    }
}

pub(crate) fn taken_elsewhere(at: &Path) -> bool {
    File::open(at).is_ok_and(|file| matches!(file.try_lock_shared(), Err(TryLockError::WouldBlock)))
}

/// Whether a command holds the lock at `at` shared. A reader finds that out by holding it whole
/// for an instant, so it looks once more where the first look met another reader.
pub(crate) fn shared_elsewhere(at: &Path) -> bool {
    shared_still(at, || std::thread::sleep(LOOKED))
}

/// [`shared_elsewhere`], waiting as `between` does before the second look.
fn shared_still(at: &Path, between: impl FnOnce()) -> bool {
    File::open(at).is_ok_and(|file| {
        let held = || matches!(file.try_lock(), Err(TryLockError::WouldBlock));
        held() && {
            between();
            held()
        }
    })
}

impl Drop for Hold {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

pub(crate) fn beside(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(SUFFIX);
    path.with_file_name(name)
}

fn held_at(at: &Path) -> std::io::Result<File> {
    let parent = at
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::private_directory(parent, true)?;
    opened(at)
}

fn opened(at: &Path) -> std::io::Result<File> {
    let mut options = File::options();
    options.read(true).write(true).create(true).truncate(false);
    fs::owner_only(&mut options);
    fs::unfollowed_unwaiting(&mut options).open(at)
}

#[cfg(test)]
mod tests;
