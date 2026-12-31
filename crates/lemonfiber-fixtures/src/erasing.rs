//! An eraser that records what it was asked to remove.
//!
//! Removal is the one operation a test cannot let reach a real filesystem and still
//! be a test, and it is also the one where *what was asked for* matters as much as
//! what came back: a run that removed the right thing and a run that removed the
//! wrong one both answer the same way. So this records, and the assertion is on the
//! paths.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lemonfiber_ports::filesystem::{Eraser, Fault};

/// An eraser that agrees to everything, or refuses everything, and remembers what it
/// was asked.
pub struct Erasing {
    refuses: Option<String>,
    asked: Mutex<Vec<PathBuf>>,
    left: Mutex<Vec<(PathBuf, Vec<PathBuf>)>>,
}

impl Erasing {
    /// One that removes whatever it is given.
    #[must_use]
    pub fn willing() -> Arc<Self> {
        Arc::new(Self {
            refuses: None,
            asked: Mutex::new(Vec::new()),
            left: Mutex::new(Vec::new()),
        })
    }

    /// One that refuses, in the platform's words.
    #[must_use]
    pub fn refusing(why: &str) -> Arc<Self> {
        Arc::new(Self {
            refuses: Some(why.to_owned()),
            asked: Mutex::new(Vec::new()),
            left: Mutex::new(Vec::new()),
        })
    }

    /// Every path it was asked to remove, in the order it was asked.
    #[must_use]
    pub fn asked(&self) -> Vec<PathBuf> {
        self.asked
            .lock()
            .map(|asked| asked.clone())
            .unwrap_or_default()
    }

    /// Every directory it was asked to empty but for what was named, with that.
    #[must_use]
    pub fn left_standing(&self) -> Vec<(PathBuf, Vec<PathBuf>)> {
        self.left
            .lock()
            .map(|left| left.clone())
            .unwrap_or_default()
    }
}

#[async_trait]
impl Eraser for Erasing {
    async fn erase(&self, path: &Path) -> Result<(), Fault> {
        crate::noted(&self.asked, path.to_path_buf());
        refusal(self.refuses.as_ref())
    }

    async fn erase_leaving(&self, path: &Path, leaving: &[PathBuf]) -> Result<(), Fault> {
        crate::noted(&self.left, (path.to_path_buf(), leaving.to_vec()));
        refusal(self.refuses.as_ref())
    }
}

/// The refusal this fixture was built to give, or none.
fn refusal(refuses: Option<&String>) -> Result<(), Fault> {
    match refuses {
        None => Ok(()),
        Some(why) => Err(Fault::new(why.clone())),
    }
}

/// An eraser that is held up in the middle of a removal until it is let go on.
#[derive(Default)]
pub struct HeldUp {
    /// Told once a removal began.
    pub began: tokio::sync::Notify,
    /// Waited for before a removal ends.
    pub go_on: tokio::sync::Notify,
}

#[async_trait]
impl Eraser for HeldUp {
    async fn erase(&self, _path: &Path) -> Result<(), Fault> {
        held_up(self).await
    }

    async fn erase_leaving(&self, _path: &Path, _leaving: &[PathBuf]) -> Result<(), Fault> {
        held_up(self).await
    }
}

/// How [`HeldUp`] removes.
async fn held_up(fake: &HeldUp) -> Result<(), Fault> {
    fake.began.notify_one();
    fake.go_on.notified().await;
    Ok(())
}
