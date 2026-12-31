//! A filesystem that keeps what was written to it.
//!
//! The other filesystem fakes answer with what a test seeded and forget writes. A claim
//! on a stack is nothing but a write somebody else can see, so this one keeps them. It
//! leaves the port's own `claim` in place, so the default a fake inherits is the one
//! exercised.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lemonfiber_ports::filesystem::{
    Fault, FileSystem, FsKind, Identity, Ownership, Storage, StorageFacts,
};

/// A filesystem holding every file written to it, and nothing else.
#[derive(Default)]
pub struct Remembering {
    held: Arc<Mutex<HashMap<PathBuf, String>>>,
    fixed: AtomicBool,
    full: AtomicBool,
    cut_off: AtomicBool,
    leaving: Mutex<Option<PathBuf>>,
    written: Mutex<Option<SystemTime>>,
    slow: Mutex<Option<Duration>>,
}

impl Remembering {
    /// What is at this path, if anything.
    #[must_use]
    pub fn at(&self, path: &Path) -> Option<String> {
        self.held
            .lock()
            .ok()
            .and_then(|held| held.get(path).cloned())
    }

    /// Say every file was last written at `at`.
    pub fn dated(&self, at: SystemTime) {
        if let Ok(mut written) = self.written.lock() {
            *written = Some(at);
        }
    }

    /// Remove nothing from now on, as where a directory may be read and not written.
    pub fn fix(&self) {
        self.fixed.store(true, Ordering::Relaxed);
    }

    /// Keep nothing written from now on, as where the disk is full.
    pub fn fill(&self) {
        self.full.store(true, Ordering::Relaxed);
    }

    /// Have each write take `long` from now on, and go on to its end where whoever writes is cut
    /// off, as one on a thread of its own does.
    pub fn slow_down(&self, long: Duration) {
        if let Ok(mut slow) = self.slow.lock() {
            *slow = Some(long);
        }
    }

    /// Have the next read answer nothing, as where what reads is cut off.
    pub fn cut_off(&self) {
        self.cut_off.store(true, Ordering::Relaxed);
    }

    /// Have the file at `path` read once more and then gone, as where another run takes it
    /// away between two looks.
    pub fn leave(&self, path: &Path) {
        if let Ok(mut leaving) = self.leaving.lock() {
            *leaving = Some(path.to_path_buf());
        }
    }

    /// `contents` put at `path`, as a write would put it.
    pub fn put(&self, path: &Path, contents: &str) {
        keep(&self.held, path, contents);
    }
}

#[async_trait]
impl FileSystem for Remembering {
    async fn canonicalize(&self, path: &Path) -> Result<PathBuf, Fault> {
        Ok(path.to_path_buf())
    }

    async fn touch(&self, _path: &Path) -> Result<(), Fault> {
        Ok(())
    }

    async fn link(&self, _from: &Path, _to: &Path) -> Result<(), Fault> {
        Ok(())
    }

    async fn identify(&self, _path: &Path) -> Result<Identity, Fault> {
        Err(Fault::new("unused"))
    }

    async fn remove(&self, path: &Path) {
        remove(self, path);
    }

    async fn written_at(&self, _path: &Path) -> Option<SystemTime> {
        self.written.lock().ok().and_then(|written| *written)
    }

    async fn read(&self, path: &Path) -> Option<String> {
        read(self, path)
    }

    async fn write(&self, path: &Path, contents: &str) {
        let slow = self.slow.lock().ok().and_then(|slow| *slow);
        let Some(long) = slow else {
            return write(self, path, contents);
        };
        let held = Arc::clone(&self.held);
        let (path, contents) = (path.to_path_buf(), contents.to_owned());
        let writing = tokio::spawn(async move {
            tokio::time::sleep(long).await;
            keep(&held, &path, &contents);
        });
        let _ = writing.await;
    }

    async fn ownership(&self, _path: &Path) -> Option<Ownership> {
        None
    }
}

/// `contents` kept at `path` in `held`.
fn keep(held: &Mutex<HashMap<PathBuf, String>>, path: &Path, contents: &str) {
    if let Ok(mut held) = held.lock() {
        held.insert(path.to_path_buf(), contents.to_owned());
    }
}

/// How `Remembering` answers `read`.
fn read(fake: &Remembering, path: &Path) -> Option<String> {
    if fake.cut_off.swap(false, Ordering::Relaxed) {
        return None;
    }
    let held = fake.at(path);
    let left = fake
        .leaving
        .lock()
        .ok()
        .and_then(|mut leaving| leaving.take_if(|one| one.as_path() == path));
    if left.is_some() {
        remove(fake, path);
    }
    held
}

/// How `Remembering` answers `write`.
fn write(fake: &Remembering, path: &Path, contents: &str) {
    if !fake.full.load(Ordering::Relaxed) {
        fake.put(path, contents);
    }
}

/// How `Remembering` answers `remove`.
fn remove(fake: &Remembering, path: &Path) {
    if fake.fixed.load(Ordering::Relaxed) {
        return;
    }
    if let Ok(mut held) = fake.held.lock() {
        held.remove(path);
    }
}

#[async_trait]
impl Storage for Remembering {
    async fn describe(&self, _path: &Path) -> StorageFacts {
        StorageFacts {
            point: PathBuf::new(),
            kind: FsKind::Linking("test".to_owned()),
            removable: false,
            available: 0,
            total: 0,
        }
    }
}

#[cfg(test)]
mod tests;
