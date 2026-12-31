use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use lemonfiber_platform::fs;

const SUFFIX: &str = ".lock";

const WITHIN: Duration = Duration::from_secs(30);

const BETWEEN: Duration = Duration::from_millis(20);

#[derive(Debug)]
pub(crate) struct Hold(File);

impl Hold {
    pub(crate) fn taken(path: &Path) -> std::io::Result<Self> {
        Self::taken_within(path, WITHIN)
    }

    fn taken_within(path: &Path, within: Duration) -> std::io::Result<Self> {
        let at = beside(path);
        let file = held_at(&at)?;
        let began = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(Self(file)),
                Err(TryLockError::Error(why)) => return Err(why),
                Err(TryLockError::WouldBlock) if began.elapsed() >= within => {
                    return Err(still_held(&at, within))
                }
                Err(TryLockError::WouldBlock) => std::thread::sleep(BETWEEN),
            }
        }
    }

    pub(crate) fn tried(at: &Path) -> Option<Self> {
        let file = held_at(at).ok()?;
        file.try_lock().ok()?;
        Some(Self(file))
    }
}

pub(crate) fn taken_elsewhere(at: &Path) -> bool {
    File::open(at).is_ok_and(|file| matches!(file.try_lock_shared(), Err(TryLockError::WouldBlock)))
}

fn still_held(at: &Path, within: Duration) -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        format!(
            "another lemonfiber run still held {} after {within:?}: end that run, or try again \
             once it is done",
            at.display()
        ),
    )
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
