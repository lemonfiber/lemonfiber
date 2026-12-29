//! What a hosted job keeps of its own wakes: when it started, when it last completed one,
//! and why the last one that came to nothing did.
//!
//! One small file per job, written whole. A job that wakes every thirty seconds does not
//! write every thirty seconds: what it keeps is written when it says something new and
//! otherwise once in [`EVERY`], which every job's grace is longer than.
//!
//! The reason is only ever one of this build's own sentences, held to that by its type, so
//! no secret, address or name a failure carried reaches the file.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::app::targets::configured;
use crate::app::watcher::checking::checked_in;
use crate::app::watcher::covering::Job;
use crate::app::Ctx;
use crate::config::paths::WAKES as RECORDS;
use crate::error::{codes, Problem};
use crate::instant::Instant;

use writing::Writing;

mod writing;

/// How long a record saying nothing new is left before it is written again.
pub(super) const EVERY: Duration = Duration::from_secs(300);

/// How long a job waits for its record to be written before it goes on.
const PATIENCE: Duration = Duration::from_secs(5);

/// What is kept where a problem's own code says nothing.
const UNSAID: &str = "It could not go on.";

/// A moment, and how long the machine had been awake at it where the machine says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Moment {
    /// The moment.
    pub(super) at: Instant,
    /// The seconds the machine had been awake since it started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) awake: Option<u64>,
}

/// A wake that came to nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Missed {
    /// When it did.
    pub(super) at: Instant,
    /// Why.
    pub(super) why: String,
}

/// What one job keeps of its wakes.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Kept {
    /// When the run going on now began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) started: Option<Moment>,
    /// The last wake it completed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) completed: Option<Moment>,
    /// The last wake that came to nothing, where none completed since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) missed: Option<Missed>,
}

/// Where `job` keeps its record, where anything is configured.
fn place(ctx: &Ctx, job: Job) -> Option<PathBuf> {
    crate::app::targets::beside_env(ctx, RECORDS)
        .map(|directory| directory.join(format!("{}.json", job.id)))
}

/// What `job` keeps, nothing where it kept nothing.
///
/// # Errors
///
/// Where the record is there and cannot be read.
pub(super) fn read(ctx: &Ctx, job: Job) -> Result<Kept, Box<Problem>> {
    crate::app::record::read(place(ctx, job).as_deref())
}

/// Forget what `job` kept, for one taken back off this machine.
pub(super) fn forget(ctx: &Ctx, job: Job) {
    if let Some(at) = place(ctx, job) {
        taken_away(&at);
    }
}

/// Remove the record at `at`, and the directory the records are in once it is empty.
fn taken_away(at: &Path) {
    let _ = std::fs::remove_file(at);
    let _ = at.parent().map(std::fs::remove_dir);
}

/// Why a wake `problem` stopped came to nothing, as it may be kept: what its code means,
/// which says nothing of this machine or of anybody in the house.
pub(crate) fn reason(problem: &Problem) -> &'static str {
    codes::declared(problem.code).map_or(UNSAID, |declared| declared.meaning())
}

/// One run of a job, keeping what its wakes come to.
pub(crate) struct Waking<'a> {
    /// The run.
    ctx: &'a Ctx,
    /// The job it is.
    job: Job,
    /// What it keeps.
    kept: Kept,
    /// When that was last written.
    written: tokio::time::Instant,
    /// Whether this run has completed a wake.
    completed: bool,
    /// The writing of it.
    writing: Writing,
}

impl<'a> Waking<'a> {
    /// The run of `job` beginning now, which is written down before its first wake. Its
    /// record is begun afresh where the last run's cannot be read, and how long the machine
    /// had been awake at that run's last wake is let go, since it may have restarted.
    pub(crate) async fn begun(ctx: &'a Ctx, job: Job) -> Self {
        let before = read(ctx, job).unwrap_or_default();
        let kept = Kept {
            started: Some(now(ctx).await),
            completed: before.completed.map(|moment| Moment {
                awake: None,
                ..moment
            }),
            missed: before.missed,
        };
        let mut run = Self {
            ctx,
            job,
            kept,
            written: tokio::time::Instant::now(),
            completed: false,
            writing: Writing::default(),
        };
        run.write().await;
        run
    }

    /// One wake completed with the settings of `woke`: kept, and checked in to the outside
    /// watcher.
    pub(crate) async fn completed(&mut self, woke: &Ctx) {
        let recovered = self.kept.missed.is_some();
        if recovered || !self.completed || self.due() {
            self.kept.completed = Some(now(self.ctx).await);
            self.kept.missed = None;
            self.completed = true;
            self.write().await;
        }
        checked_in(woke, self.job).await;
    }

    /// One wake came to nothing, and why. It checks in nowhere.
    pub(crate) async fn missed(&mut self, why: &'static str) {
        let said = self.kept.missed.as_ref().is_some_and(|one| one.why == why);
        if !said || self.due() {
            self.kept.missed = Some(Missed {
                at: self.ctx.stamp(),
                why: why.to_owned(),
            });
            self.write().await;
        }
    }

    /// Whether what is kept was last written long enough ago to be written again.
    fn due(&self) -> bool {
        self.written.elapsed() >= EVERY
    }

    /// Write what is kept, best effort; nothing on a rehearsal. Where the settings are gone
    /// nothing is kept and what was is taken away, so a removal is left with nothing of it,
    /// also one going on while this writes. A drive that does not answer holds the job up for
    /// no longer than [`PATIENCE`], and is not asked again until it does.
    async fn write(&mut self) {
        let place = place(self.ctx, self.job).filter(|_| !self.ctx.dry_run);
        let Some(at) = place else {
            return;
        };
        let ctx = self.ctx.clone();
        let text = serde_json::to_string(&self.kept).unwrap_or_default();
        let work = Box::new(move || {
            if configured(&ctx) {
                let _ = crate::config::store::write(&at, &text);
            }
            if !configured(&ctx) {
                taken_away(&at);
            }
        });
        if self.writing.begun(PATIENCE, work).await {
            self.written = tokio::time::Instant::now();
        }
    }
}

/// This moment, with how long the machine has been awake at it.
async fn now(ctx: &Ctx) -> Moment {
    Moment {
        at: ctx.stamp(),
        awake: ctx.started.awake().await,
    }
}

#[cfg(test)]
mod tests;
