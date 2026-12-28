//! That an operation holding the stack is still at work, said in its claim by each step it
//! finishes.
//!
//! Never by the time passing: a run that hangs holding the stack finishes no step, and
//! whoever waits for it gives up on it as on one that says nothing.

use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::Mutex;

use crate::ports::FileSystem;

/// The claim of an operation that holds the stack, as it stands on this machine.
pub struct Going {
    path: PathBuf,
    filesystem: Arc<dyn FileSystem>,
    said: Mutex<Said>,
}

/// What a claim says.
struct Said {
    /// What it said when it was made: the process, since when and what it is doing.
    first: String,
    /// How many steps the operation has finished since.
    steps: u64,
    /// What it says now.
    now: String,
}

impl Going {
    /// The claim at `path`, which says `first`.
    pub(super) fn made(path: PathBuf, first: String, filesystem: Arc<dyn FileSystem>) -> Arc<Self> {
        Arc::new(Self {
            path,
            filesystem,
            said: Mutex::new(Said {
                now: first.clone(),
                first,
                steps: 0,
            }),
        })
    }

    /// Say in the claim that another step is finished, where it is still this operation's.
    pub(crate) async fn went_on(&self) {
        let mut said = self.said.lock().await;
        if self.filesystem.read(&self.path).await.as_ref() != Some(&said.now) {
            return;
        }
        let steps = said.steps.saturating_add(1);
        let next = format!("{}\n{steps}", said.first);
        self.filesystem.write(&self.path, &next).await;
        if self.filesystem.read(&self.path).await.as_ref() == Some(&next) {
            said.steps = steps;
            said.now = next;
        }
    }

    /// Remove the claim, where it is still the one this operation wrote. One cut short after
    /// it was written, as by a disk that filled up, still is.
    pub(super) async fn given_back(&self) {
        let said = self.said.lock().await;
        let standing = self.filesystem.read(&self.path).await;
        if standing.is_some_and(|standing| said.now.starts_with(&standing)) {
            self.filesystem.remove(&self.path).await;
        }
    }
}
