//! This process being told to end: at its keyboard, by whoever runs it, or by the terminal it
//! was started from going away.
//!
//! Listened for, so that what this process started can be ended and what it holds given back
//! before it ends as it was told to.

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::{Ending, Listening};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{Ending, Listening};

#[cfg(test)]
#[cfg(unix)]
mod tests;
