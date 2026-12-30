//! A program on Unix, which holds nothing together.

use std::io;
use std::process::ExitStatus;

use rustix::process::{kill_process, Pid, Signal};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};

use super::Told;

/// A program this process started.
#[derive(Debug)]
pub struct Held(Child);

impl Held {
    /// Whether everything a program starts is held with it.
    pub const WHOLE: bool = false;

    /// Start `command`, itself ended where it is let go of before it ended.
    ///
    /// # Errors
    ///
    /// Where the platform does not start it.
    pub fn start(mut command: Command) -> io::Result<Self> {
        command.kill_on_drop(true).spawn().map(Self)
    }

    /// The number the platform gave it, while it has not been waited for.
    #[must_use]
    pub fn id(&self) -> Option<u32> {
        self.0.id()
    }

    /// What is written to it, once.
    pub fn stdin(&mut self) -> Option<ChildStdin> {
        self.0.stdin.take()
    }

    /// What it writes, once.
    pub fn stdout(&mut self) -> Option<ChildStdout> {
        self.0.stdout.take()
    }

    /// What it writes to its standard error, once.
    pub fn stderr(&mut self) -> Option<ChildStderr> {
        self.0.stderr.take()
    }

    /// Wait for the program itself to end.
    ///
    /// # Errors
    ///
    /// Where the platform does not say how it ended.
    pub async fn wait(&mut self) -> io::Result<ExitStatus> {
        self.0.wait().await
    }

    /// How the program itself ended, where it has.
    pub fn over(&mut self) -> Option<ExitStatus> {
        self.0.try_wait().ok().flatten()
    }

    /// Let go of a program that ended by itself, and of what it left running.
    pub fn let_run(self) {
        drop(self);
    }

    /// Ask everything held with it to end, and answer whether all of it has: never here,
    /// where nothing is held with it.
    pub fn ended(&mut self) -> bool {
        let _reaped = self.0.try_wait();
        false
    }
}

/// Tell the process `pid` `what`, where it is the `same` process still.
pub fn told(pid: u32, what: Told, same: &dyn Fn() -> bool) {
    let signal = match what {
        Told::Still => Signal::STOP,
        Told::End => Signal::KILL,
    };
    if let Some(pid) = i32::try_from(pid).ok().and_then(Pid::from_raw) {
        sent(pid, signal, same);
    }
}

/// Send `signal` to `pid` through a handle taken before it is asked whether it is the `same`.
#[cfg(target_os = "linux")]
fn sent(pid: Pid, signal: Signal, same: &dyn Fn() -> bool) {
    let held = rustix::process::pidfd_open(pid, rustix::process::PidfdFlags::empty());
    through(held, (pid, signal), same);
}

/// Send `signal` through `held`, the handle on `pid`, or by its number on a kernel that gives
/// none; a process that is gone is sent nothing.
#[cfg(target_os = "linux")]
fn through(
    held: rustix::io::Result<std::os::fd::OwnedFd>,
    (pid, signal): (Pid, Signal),
    same: &dyn Fn() -> bool,
) {
    match held {
        Ok(held) if same() => {
            let _ = rustix::process::pidfd_send_signal(held, signal);
        }
        Ok(_) | Err(rustix::io::Errno::SRCH) => {}
        Err(_) => numbered(pid, signal, same),
    }
}

/// Send `signal` to `pid` where it is the `same` process still.
#[cfg(not(target_os = "linux"))]
fn sent(pid: Pid, signal: Signal, same: &dyn Fn() -> bool) {
    numbered(pid, signal, same);
}

/// Send `signal` to whatever has the number `pid`, asked first whether it is the `same`.
fn numbered(pid: Pid, signal: Signal, same: &dyn Fn() -> bool) {
    if same() {
        let _ = kill_process(pid, signal);
    }
}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests;
