//! This process being told to end: at its keyboard, by whoever runs it, or by the terminal it
//! was started from going away.
//!
//! Listened for, so that what this process started can be ended and what it holds given back
//! before it ends as it was told to.

use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::{Ending, Listening};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{Ending, Listening};

/// Whether this process was told to end.
static TOLD: AtomicBool = AtomicBool::new(false);

/// Whether this process was told to end, as a [`Listening`] heard it.
#[must_use]
pub fn told() -> bool {
    TOLD.load(Ordering::Acquire)
}

/// Note that this process was told to end.
fn note() {
    TOLD.store(true, Ordering::Release);
}

#[cfg(test)]
#[cfg(unix)]
mod tests;
