//! A program on Windows and the job it is in.

use std::io;
use std::process::ExitStatus;

use process_wrap::tokio::{ChildWrapper, CommandWrap, JobObject, KillOnDrop};
use tokio::process::{ChildStderr, ChildStdin, ChildStdout, Command};

use super::Told;

/// A program this process started, and the job it is in.
#[derive(Debug)]
pub struct Held(Box<dyn ChildWrapper>);

impl Held {
    /// Whether everything a program starts is held with it.
    pub const WHOLE: bool = true;

    /// Start `command` in a job of its own, which ends where it is let go of.
    ///
    /// # Errors
    ///
    /// Where the platform does not start it, or gives it no job.
    pub fn start(command: Command) -> io::Result<Self> {
        CommandWrap::from(command)
            .wrap(KillOnDrop)
            .wrap(JobObject)
            .spawn()
            .map(Self)
    }

    /// The number the platform gave it, while it has not been waited for.
    #[must_use]
    pub fn id(&self) -> Option<u32> {
        self.0.id()
    }

    /// What is written to it, once.
    pub fn stdin(&mut self) -> Option<ChildStdin> {
        self.0.stdin().take()
    }

    /// What it writes, once.
    pub fn stdout(&mut self) -> Option<ChildStdout> {
        self.0.stdout().take()
    }

    /// What it writes to its standard error, once.
    pub fn stderr(&mut self) -> Option<ChildStderr> {
        self.0.stderr().take()
    }

    /// Wait for the program itself to end, whatever else is in its job.
    ///
    /// # Errors
    ///
    /// Where the platform does not say how it ended.
    pub async fn wait(&mut self) -> io::Result<ExitStatus> {
        self.0.inner_mut().wait().await
    }

    /// How the program itself ended, where it has, whatever else is in its job.
    pub fn over(&mut self) -> Option<ExitStatus> {
        self.0.inner_mut().try_wait().ok().flatten()
    }

    /// Let go of a program that ended by itself. A job with something left in it is left
    /// open until this process ends, since closing it ends what is in it.
    pub fn let_run(mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            drop(self.0.into_inner());
        }
    }

    /// Ask everything in the job to end, and answer whether all of it has.
    pub fn ended(&mut self) -> bool {
        let _asked = self.0.start_kill();
        matches!(self.0.try_wait(), Ok(Some(_)))
    }
}

/// Nothing: here a process ends with the job it is in.
pub fn told(_pid: u32, _what: Told, _same: &dyn Fn() -> bool) {}

#[cfg(test)]
mod tests;
