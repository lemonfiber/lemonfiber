//! Running a program and waiting for it to finish.
//!
//! Compose is driven as a subprocess because profiles are a Compose concept and
//! reimplementing them against the Engine API would mean owning their semantics.
//! Construction of the argument vector is pure and lives elsewhere; this port
//! only executes what it is handed.

use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use thiserror::Error;
use tokio::sync::mpsc::{channel, Receiver};

use lemonfiber_error::codes::proc::{MISSING_PROGRAM, UNUSABLE_PROGRAM};
use lemonfiber_error::{Diagnose, Problem, Remedy, State};

/// What a finished process left behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// The exit status, absent when a signal ended the process.
    pub status: Option<i32>,
    /// Everything written to standard output.
    pub stdout: String,
    /// Everything written to standard error.
    pub stderr: String,
}

impl Output {
    /// Whether the program exited cleanly.
    #[must_use]
    pub fn succeeded(&self) -> bool {
        self.status == Some(0)
    }
}

/// A program could not be run.
#[derive(Debug, Error)]
pub enum Failure {
    /// The program is not installed, or is not on the path.
    #[error("{program} was not found")]
    NotFound {
        /// The program that was looked for.
        program: String,
    },
    /// The program exists but could not be started.
    #[error("{program} could not be started: {reason}")]
    Unusable {
        /// The program that was found.
        program: String,
        /// The operating system's own words.
        reason: String,
    },
}

impl Diagnose for Failure {
    fn problem(&self) -> Problem {
        match self {
            Self::NotFound { program } => Problem::new(
                MISSING_PROGRAM,
                format!("{program} is not installed"),
                "lemonfiber drives your container engine through this program, so nothing can be started or stopped without it.",
                Remedy::new("Install Docker Desktop, or Docker Engine on Linux")
                    .with_detail("https://docs.docker.com/get-started/get-docker/"),
            )
            .in_state(State::Guided),
            Self::Unusable { program, reason } => Problem::new(
                UNUSABLE_PROGRAM,
                format!("{program} is installed but would not start"),
                "The program is present, so this is usually a permission or daemon problem rather than a missing install.",
                Remedy::new("Check that the container engine is running, then try again"),
            )
            .with_detail(reason.clone()),
        }
    }
}

/// What a running process emits as it goes: a line of its output, then its exit.
///
/// The line half is for a command whose progress the operator should watch happen
/// — an image pull that would otherwise be a silent multi-minute wait — so the
/// output is handed back a line at a time rather than in one lump at the end. The
/// two of a process's streams are merged in arrival order; which one a line came
/// from does not change what a pull's progress means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    /// A line the process wrote.
    Line(String),
    /// The process ended with this exit status, absent when a signal ended it.
    Ended(Option<i32>),
}

/// A process that may still run after the program that started it was stopped.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct Survivor {
    /// The number the platform gave it.
    pub pid: u32,
    /// When it started, in whole seconds since the epoch: with the number, which process it is.
    pub started: u64,
    /// What the platform calls it.
    pub name: String,
    /// When the platform said this machine started, as [`Self::started`] was read. A platform
    /// that counts a start from there says another one of the same process once its clock is
    /// set.
    #[serde(skip)]
    pub booted: u64,
}

/// What still runs of everything a lemonfiber that is gone had started.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Traced {
    /// Each process found to.
    pub running: Vec<Survivor>,
    /// Whether nothing else can, since every process there is could be looked at.
    pub every: bool,
}

/// What may still run of the programs of one operation that were stopped, noted as each one
/// is.
#[derive(Debug, Clone, Default)]
pub struct Stopped(Arc<Mutex<Vec<Survivor>>>);

impl Stopped {
    /// Note `left`, which a stop could not prove ended.
    pub fn note(&self, left: Vec<Survivor>) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(left);
    }

    /// Everything noted.
    #[must_use]
    pub fn left(&self) -> Vec<Survivor> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl std::fmt::Debug for Emitted {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Emitted")
    }
}

/// Hands over what a program emits as it emits it.
#[async_trait]
pub trait Emitting: Send {
    /// The next thing it emitted, or nothing once its exit was handed over.
    async fn next(&mut self) -> Option<Progress>;
}

/// What a running program emits, and the program itself: dropped before the program ended, it
/// stops it and everything it started, and returns once that is done.
pub struct Emitted(Box<dyn Emitting>);

impl Emitted {
    /// What `emitting` hands over.
    #[must_use]
    pub fn of(emitting: impl Emitting + 'static) -> Self {
        Self(Box::new(emitting))
    }

    /// The next thing the program emitted, or nothing once its exit was handed over.
    pub async fn recv(&mut self) -> Option<Progress> {
        self.0.next().await
    }
}

#[async_trait]
impl Emitting for Receiver<Progress> {
    async fn next(&mut self) -> Option<Progress> {
        self.recv().await
    }
}

/// Runs a program, either to completion or streaming its progress.
#[async_trait]
pub trait Runner: Send + Sync {
    /// Run `argv` and wait for it to finish.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the program cannot be run at all. A program that
    /// runs and exits non-zero is a successful call with a failed [`Output`] —
    /// those are different events and the caller decides what each means.
    async fn run(&self, argv: &[String]) -> Result<Output, Failure>;

    /// Run `argv` with these variables set in the environment it inherits, and wait
    /// for it to finish.
    ///
    /// For a program whose behaviour this machine's own configuration would otherwise
    /// decide, where the caller has to settle it instead. The default runs `argv` as
    /// [`Self::run`] does and sets nothing, which is the whole of what a stand-in that
    /// starts no process can do; the implementation that starts a real one overrides
    /// it to set every variable.
    ///
    /// # Errors
    ///
    /// As [`Self::run`].
    async fn run_with(&self, argv: &[String], env: &[(String, String)]) -> Result<Output, Failure> {
        let _ = env;
        self.run(argv).await
    }

    /// Spawn `argv` and stream what it emits as it emits it — each line, then the
    /// exit — for a long command whose progress should be seen rather than waited
    /// on in silence. The stream ends after the [`Progress::Ended`] event.
    ///
    /// The default runs to completion and replays the buffered output as a stream:
    /// correct, but not live, so an implementation whose whole point is liveness —
    /// the one that talks to a real process — overrides it to send each line as it
    /// lands.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the program cannot be spawned at all. A non-zero
    /// exit arrives as a [`Progress::Ended`] on the stream, not an error here.
    async fn stream(&self, argv: &[String]) -> Result<Emitted, Failure> {
        streamed(self, argv).await
    }

    /// Run `argv`, a program that hands something over to the operator and is never stopped:
    /// neither it nor anything it starts ends with this one. One that still runs after a
    /// moment is answered as having succeeded.
    ///
    /// The default runs `argv` as [`Self::run`] does.
    ///
    /// # Errors
    ///
    /// As [`Self::run`].
    async fn run_apart(&self, argv: &[String]) -> Result<Output, Failure> {
        self.run(argv).await
    }

    /// This runner as one operation uses it: what may still run of a program it stops is
    /// noted in `stopped`.
    ///
    /// The default is this one as it stands, since a stand-in that starts no process stops
    /// none.
    fn under(&self, stopped: &Stopped) -> Option<Arc<dyn Runner>> {
        let _ = stopped;
        None
    }

    /// Which of `these` still run: one whose number is now another process's does not.
    ///
    /// The default names none.
    async fn standing(&self, these: &[Survivor]) -> Vec<Survivor> {
        let _ = these;
        Vec::new()
    }

    /// What still runs of everything the lemonfiber that had the number `run` started from the
    /// second `since` on.
    ///
    /// The default found nothing and looked nowhere.
    async fn started_by(&self, run: u32, since: u64) -> Traced {
        let _ = (run, since);
        Traced::default()
    }
}

/// The default stream: run to completion, then replay what was buffered.
async fn streamed<R: Runner + ?Sized>(runner: &R, argv: &[String]) -> Result<Emitted, Failure> {
    let output = runner.run(argv).await?;
    let (sender, receiver) = channel(64);
    tokio::spawn(async move {
        for line in output.stdout.lines().chain(output.stderr.lines()) {
            let _ = sender.send(Progress::Line(line.to_owned())).await;
        }
        let _ = sender.send(Progress::Ended(output.status)).await;
    });
    Ok(Emitted::of(receiver))
}

#[cfg(test)]
mod tests;
