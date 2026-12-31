//! Which machine this is, and every operation whose meaning differs from one platform
//! to the next.
//!
//! The one crate of the workspace that asks what it is compiled for. [`host`] decides
//! the operating system and the environment as pure functions over what it is handed,
//! [`awake`] reads the clock that stands still while the machine sleeps,
//! [`fs`] holds the single file operations that differ, [`beneath`] the walk beneath a
//! directory somebody else can write, through each step's own handle, [`shell`] how a word
//! is quoted for whichever shell reads it, [`together`] a program held with what it starts,
//! and [`ending`] how this process is told to end. Everything else calls these and never
//! asks, which an architecture test holds.
//!
//! It depends on nothing of ours, so every crate of the workspace may reach it.

pub mod awake;
pub mod beneath;
pub mod ending;
pub mod fs;
pub mod host;
pub mod shell;
pub mod together;

#[cfg(test)]
mod scratch;
