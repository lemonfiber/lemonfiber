//! What gives a claim back, and every claim that is still to be given back as this process
//! ends.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::runtime::{Handle, Id};

use super::left;
use super::said::{unnamed, waited_for};
use crate::ports::process::Stopped;
use crate::ports::{FileSystem, Narrator, Runner};

/// The claim file, and the filesystem it is removed through.
#[derive(Clone)]
pub(super) struct Held {
    pub(super) path: PathBuf,
    /// What this operation wrote, so a claim another took by force is not removed with it.
    pub(super) written: String,
    pub(super) filesystem: Arc<dyn FileSystem>,
    /// Asked which of what this operation stopped still runs.
    pub(super) runner: Arc<dyn Runner>,
    /// What may still run of what this operation stopped.
    pub(super) stopped: Stopped,
    /// Told what is left where the claim cannot be made to name it.
    pub(super) narrator: Arc<dyn Narrator>,
    /// Whether nothing is left to do about it.
    pub(super) given: bool,
    /// Whether it was let go of before, and what was to give it back was ended.
    pub(super) again: bool,
}

/// Every claim an operation let go of that nothing gave back, since what was to do that was
/// ended first.
static OWED: Mutex<Vec<Held>> = Mutex::new(Vec::new());

/// Each runtime that is ending.
static ENDING: Mutex<Vec<Id>> = Mutex::new(Vec::new());

/// `runtime` is ending from now on.
pub(super) fn ends(runtime: &Handle) {
    ENDING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(runtime.id());
}

/// Give back every claim that is owed.
pub(super) async fn all_given_back() {
    let owed = std::mem::take(&mut *OWED.lock().unwrap_or_else(PoisonError::into_inner));
    for mut held in owed {
        held.let_go().await;
        held.given = true;
    }
}

/// Whether the runtime this runs on is ending.
fn ending() -> bool {
    let ending = ENDING.lock().unwrap_or_else(PoisonError::into_inner);
    Handle::try_current().is_ok_and(|runtime| ending.contains(&runtime.id()))
}

impl Drop for Held {
    /// Dropping cannot wait, so what gives the claim back is handed to the runtime the work was
    /// running on. Outside a runtime, on one that is ending and where that was ended itself,
    /// the claim is owed until [`all_given_back`] is asked for.
    fn drop(&mut self) {
        if self.given {
            return;
        }
        let runtime = Handle::try_current().ok();
        let runtime = runtime.filter(|_| !self.again && !ending());
        let mut held = self.clone();
        held.again = true;
        if let Some(runtime) = runtime {
            runtime.spawn(held.given_back());
        } else {
            OWED.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(held);
        }
    }
}

impl Held {
    /// Remove the claim, where it is still the one this operation wrote. One cut short after
    /// it was written, as by a disk that filled up, still is; one with nothing in it may be
    /// another run's that is just being written, where this was begun before. Where something
    /// of what was stopped may still run, the claim stays and names it.
    ///
    /// Still owed where the runtime is ending, which can cut off a read or a write and have
    /// it answer as though nothing were there.
    pub(super) async fn given_back(mut self) {
        self.let_go().await;
        self.given = !ending();
    }

    /// Remove the claim, or have it name what may still run.
    async fn let_go(&self) {
        let standing = self.filesystem.read(&self.path).await;
        let ours = |standing: String| {
            !(self.again && standing.is_empty()) && self.written.starts_with(&standing)
        };
        if !standing.is_some_and(ours) {
            return;
        }
        let left = self.runner.standing(&self.stopped.left()).await;
        if left.is_empty() {
            self.filesystem.remove(&self.path).await;
            return;
        }
        let naming = left::naming(&self.written, &left);
        self.filesystem.write(&self.path, &naming).await;
        let named = self.filesystem.read(&self.path).await;
        let said = if named.as_deref() == Some(naming.as_str()) {
            waited_for(&left)
        } else {
            unnamed(&self.path, &left)
        };
        self.narrator.say(&said).await;
    }
}
