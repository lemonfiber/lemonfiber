//! A program held together with what it starts, as far as the platform holds that together.
//!
//! Windows puts a program in a job before it runs, and whatever it starts is in that job too:
//! the job ends as one, also where this process ends without a word. Unix has nothing that
//! does, so there each process is told by its own number, through a handle on that very
//! process where the kernel gives one.

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::{told, Held};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{told, Held};

/// What a process is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Told {
    /// To hold still, so that it starts nothing.
    Still,
    /// To end at once.
    End,
}

#[cfg(test)]
mod tests;
