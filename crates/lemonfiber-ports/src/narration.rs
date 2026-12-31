//! Saying what a wait is waiting for, while it is still waiting.
//!
//! A command that reaches the container engine spends minutes doing it, and for most
//! of that there is nothing to run and nothing to read — only a poll that keeps
//! coming back with the same answer. Silence there is indistinguishable from a hang.
//!
//! The logic above this boundary has no terminal and must not gain one, so it says
//! what it is waiting for and a surface decides where those words land: an indented
//! line under the command, an event on the stream a browser holds open. That is the
//! same division a streamed pull already makes, arriving as a port rather than as a
//! channel because a wait is reached through a dispatcher that hands back one value
//! at the end.

use async_trait::async_trait;

/// Where a long-running command says what it is doing while it does it.
#[async_trait]
pub trait Narrator: Send + Sync {
    /// Say one line, now.
    ///
    /// Nothing comes back, and nothing can go wrong that a caller could act on: a
    /// wait that could fail because nobody was listening would be a wait made worse
    /// by the reporting added to it.
    async fn say(&self, said: &str);

    /// What this run waits for before it can begin, or nothing once it waits no more.
    async fn waits(&self, _for: Option<&str>) {}

    /// Hand on one line the container engine wrote while pulling images, as it wrote it.
    async fn pulled(&self, _line: &str) {}

    /// Hand on one line a service wrote to its log, as it arrived.
    async fn logged(&self, _line: &crate::docker::LogLine) {}

    /// The logs a read asked for are open, and their lines follow.
    async fn logs_opened(&self) {}

    /// Tell the household member who asked for something that the house now holds it,
    /// on what they alone hear.
    async fn arrived(&self, _arrival: &Arrival<'_>) {}

    /// Let go of whatever is kept to tell a household member who has been removed.
    async fn removed(&self, _member: &str) {}
}

/// Something a household member asked for that the house now holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arrival<'a> {
    /// The member who asked.
    pub member: &'a str,
    /// What names the ask, the same each time it is named.
    pub ask: &'a str,
    /// What they asked for, by its title.
    pub title: &'a str,
}

/// The narrator for a run nobody is listening to.
///
/// A value rather than an absence, so a wait says what it is waiting for exactly
/// once in the source — the alternative is every call site asking whether anyone is
/// there, which is the branch that gets forgotten on the path that matters.
pub struct Silent;

#[async_trait]
impl Narrator for Silent {
    async fn say(&self, _said: &str) {}
}

#[cfg(test)]
mod tests;
