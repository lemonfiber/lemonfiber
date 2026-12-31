//! A tree a test described rather than one it had to create.
//!
//! What the reckoning above this port turns on is not any real disk's contents but
//! the shape of them: a file with two names, one with one, an archive beside what
//! was unpacked from it. Writing those out on a real filesystem means creating
//! hardlinks in a temporary directory, which works on the machines it works on and
//! is a different test on the ones it does not.
//!
//! So the tree is a list of entries the test wrote down, answered for whichever
//! root is asked about — a walk is a walk of what is beneath a path, so an entry
//! that is not beneath the one asked for is not part of the answer.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use lemonfiber_ports::filesystem::Fault;
use lemonfiber_ports::occupancy::{Occupancy, Occupant};
use tokio::sync::mpsc::{Receiver, Sender};

/// A walk over a tree a test wrote down.
pub struct Walking {
    held: Vec<Vec<Occupant>>,
    walks: AtomicUsize,
    refuses: Option<String>,
    takes: Duration,
    leaves_out: Option<PathBuf>,
    unended: Option<Mutex<Vec<Sender<Occupant>>>>,
}

impl Walking {
    /// A tree holding exactly these files.
    #[must_use]
    pub fn holding(held: Vec<Occupant>) -> Arc<Self> {
        Self::in_turn(vec![held])
    }

    /// A tree holding what each of these says on the walk of its turn, and on every walk
    /// after the last what the last says.
    #[must_use]
    pub fn in_turn(held: Vec<Vec<Occupant>>) -> Arc<Self> {
        Arc::new(Self {
            held,
            ..Self::bare()
        })
    }

    /// The same tree, each walk of which takes `span`.
    #[must_use]
    pub fn taking(held: Vec<Occupant>, span: Duration) -> Arc<Self> {
        Arc::new(Self {
            held: vec![held],
            takes: span,
            ..Self::bare()
        })
    }

    /// A tree that refuses a walk of the file `path` and names it in no walk of its folder.
    #[must_use]
    pub fn leaving_out(path: &Path) -> Arc<Self> {
        Arc::new(Self {
            leaves_out: Some(path.to_path_buf()),
            ..Self::bare()
        })
    }

    /// A tree no walk of which sends anything or ends.
    #[must_use]
    pub fn unending() -> Arc<Self> {
        Arc::new(Self {
            unended: Some(Mutex::default()),
            ..Self::bare()
        })
    }

    /// A tree holding nothing, walked at once.
    const fn bare() -> Self {
        Self {
            held: Vec::new(),
            walks: AtomicUsize::new(0),
            refuses: None,
            takes: Duration::ZERO,
            leaves_out: None,
            unended: None,
        }
    }

    /// A tree that is there and will not be read, in the platform's words.
    #[must_use]
    pub fn refusing(why: &str) -> Arc<Self> {
        Arc::new(Self {
            refuses: Some(why.to_owned()),
            ..Self::bare()
        })
    }
}

#[async_trait]
impl Occupancy for Walking {
    async fn beneath(&self, root: &Path) -> Result<Receiver<Occupant>, Fault> {
        walked(self, root).await
    }
}

/// What a walk of `root` in `walking` comes to, once its time is over.
async fn walked(walking: &Walking, root: &Path) -> Result<Receiver<Occupant>, Fault> {
    tokio::time::sleep(walking.takes).await;
    if let Some(unended) = &walking.unended {
        let (sender, receiver) = tokio::sync::mpsc::channel(1);
        unended
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(sender);
        return Ok(receiver);
    }
    sent(beneath(walking, root)?).await
}

/// These files, sent as a walk sends them.
async fn sent(found: Vec<Occupant>) -> Result<Receiver<Occupant>, Fault> {
    let (sender, receiver) = tokio::sync::mpsc::channel(found.len().max(1));
    for occupant in found {
        let _ = sender.send(occupant).await;
    }
    Ok(receiver)
}

/// What this fixture holds under a root, or the refusal it was built to give.
fn beneath(walking: &Walking, root: &Path) -> Result<Vec<Occupant>, Fault> {
    if let Some(why) = &walking.refuses {
        return Err(Fault::new(why.clone()));
    }
    let turn = walking.walks.load(Ordering::Relaxed);
    let held = walking.held.get(turn).or_else(|| walking.held.last());
    if walking.leaves_out.as_deref() == Some(root)
        || held.is_some_and(|held| held.iter().any(|occupant| occupant.path == root))
    {
        return Err(Fault::new("not a directory"));
    }
    walking.walks.store(turn + 1, Ordering::Relaxed);
    Ok(held
        .into_iter()
        .flatten()
        .filter(|occupant| occupant.path.starts_with(root))
        .cloned()
        .collect())
}

#[cfg(test)]
mod tests;
