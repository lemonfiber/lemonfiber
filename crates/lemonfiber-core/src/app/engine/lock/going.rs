//! That an operation holding the stack is still at work, said in its claim by each step it
//! finishes.
//!
//! Never by the time passing: a run that hangs holding the stack finishes no step, and
//! whoever waits for it gives up on it as on one that says nothing.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::ports::FileSystem;

/// What the line counting the steps begins with.
const STEP: &str = "step";

/// How long goes by at the least between two steps said in the claim: far under how long
/// whoever waits gives an operation that says nothing, and long enough that the lines of a pull
/// do not each write the file.
pub(super) const APART: Duration = Duration::from_secs(5);

/// The claim of an operation that holds the stack, as it stands on this machine.
///
/// What an operation carries along with it, and no hold on the stack: one kept for longer than
/// the operation says nothing any more.
pub struct Going {
    path: PathBuf,
    filesystem: Arc<dyn FileSystem>,
    /// What the claim said when it was made: the process, since when and what it is doing.
    first: String,
    said: Mutex<Said>,
    /// Whether the operation let go of the stack.
    over: AtomicBool,
}

/// How far a claim says its operation has come.
struct Said {
    /// How many steps it has finished since the claim was made.
    steps: u64,
    /// What the claim says now.
    now: String,
    /// What it was last seen to say, which still stands where the last step could not be
    /// written.
    before: String,
    /// When that was said.
    at: Instant,
}

impl Going {
    /// The claim at `path`, which says `first`.
    pub(super) fn made(path: PathBuf, first: String, filesystem: Arc<dyn FileSystem>) -> Arc<Self> {
        Arc::new(Self {
            path,
            filesystem,
            said: Mutex::new(Said {
                steps: 0,
                now: first.clone(),
                before: first.clone(),
                at: Instant::now(),
            }),
            first,
            over: AtomicBool::new(false),
        })
    }

    /// Whether the operation holds the stack still.
    pub(super) fn holds(&self) -> bool {
        !self.over.load(Ordering::Acquire)
    }

    /// The operation lets go of the stack, and finishes no step of it any more.
    pub(super) fn ends(&self) {
        self.over.store(true, Ordering::Release);
    }

    /// Say in the claim that another step is finished, where it is still this operation's.
    ///
    /// Written by a task of its own: an operation cut off here lets go of the stack once that
    /// has ended, so nothing is written after the claim is gone.
    pub(crate) async fn went_on(self: &Arc<Self>) {
        if !self.due(self.said.lock().await.at) {
            return;
        }
        let going = Arc::clone(self);
        let _ = tokio::spawn(async move { going.stepped().await }).await;
    }

    /// Whether a step is to be said, the last one having been said `at`.
    fn due(&self, at: Instant) -> bool {
        self.holds() && at.elapsed() >= APART
    }

    /// Say it, holding what the claim says until it is written.
    async fn stepped(&self) {
        let mut said = self.said.lock().await;
        let standing = self.standing().await.filter(|now| said.stands_as(now));
        let Some(standing) = standing.filter(|_| self.due(said.at)) else {
            return;
        };
        said.steps = said.steps.saturating_add(1);
        let next = format!("{}\n{STEP} {}", self.first, said.steps);
        said.before = standing;
        said.now = next;
        said.at = Instant::now();
        self.filesystem.write(&self.path, &said.now).await;
    }

    /// What this operation's claim says, where that is what stands: one cut short after it was
    /// written, as by a disk that filled up, still does. One with nothing in it may be another
    /// run's that is just being written.
    pub(super) async fn claim(&self) -> Option<String> {
        let said = self.said.lock().await;
        let standing = self.standing().await?;
        (said.stands_as(&standing) || cut_short(&said.now, &standing)).then(|| said.now.clone())
    }

    /// What the claim file holds now.
    async fn standing(&self) -> Option<String> {
        self.filesystem.read(&self.path).await
    }
}

impl Said {
    /// Whether `standing` is what this claim says, or was last seen to say.
    fn stands_as(&self, standing: &str) -> bool {
        standing == self.now || standing == self.before
    }
}

/// Whether `standing` is the beginning of `written`.
fn cut_short(written: &str, standing: &str) -> bool {
    !standing.is_empty() && written.starts_with(standing)
}
