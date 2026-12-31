//! A narrator that keeps every line it is told, for a test to read back.

use std::sync::Mutex;

use async_trait::async_trait;
use lemonfiber_ports::docker::LogLine;
use lemonfiber_ports::narration::{Arrival, Narrator};

/// What a narrator watching something answers as each line is said.
type Watched = Box<dyn Fn() -> bool + Send + Sync>;

/// What is done as a log is opened, or as each line of one is handed on.
type Heeded = Box<dyn Fn() + Send + Sync>;

/// Everything a run said, and every line of a pull it handed on, each in its order.
#[derive(Default)]
pub struct Heard {
    /// What was said.
    said: Mutex<Vec<String>>,
    /// What a pull wrote.
    pulled: Mutex<Vec<String>>,
    /// What each service wrote to its log, as it was handed on.
    logged: Mutex<Vec<String>>,
    /// Each arrival a member was told of: who, which ask, and its title.
    arrived: Mutex<Vec<[String; 3]>>,
    /// Each member let go of.
    removed: Mutex<Vec<String>>,
    /// Each thing the run waited for before it could begin, and each end of a wait.
    waited: Mutex<Vec<Option<String>>>,
    /// What it asks as each line is said, where it watches something.
    watching: Option<Watched>,
    /// What that answered for each line said.
    seen: Mutex<Vec<bool>>,
    /// What it does as each line of a log is handed on, where it does anything.
    heeding: Option<Heeded>,
    /// What it does as a log it reads is opened, where it does anything.
    opening: Option<Heeded>,
}

impl Heard {
    /// A narrator asking `watched` as each line is said, so a test can tell what had
    /// already happened by the time it was.
    #[must_use]
    pub fn watching(watched: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        Self {
            watching: Some(Box::new(watched)),
            ..Self::default()
        }
    }

    /// A narrator doing `heeded` once it holds each line of a log, so a test can change
    /// something between one line and the next.
    #[must_use]
    pub fn heeding(heeded: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            heeding: Some(Box::new(heeded)),
            ..Self::default()
        }
    }

    /// A narrator doing `heeded` as a log it reads is opened, so a test can change something
    /// before the first line.
    #[must_use]
    pub fn opening(heeded: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            opening: Some(Box::new(heeded)),
            ..Self::default()
        }
    }

    /// Every line heard so far.
    ///
    /// A poisoned lock reads as nothing said, which fails a test that expected a line
    /// rather than passing one that expected none without having looked.
    #[must_use]
    pub fn said(&self) -> Vec<String> {
        self.said
            .lock()
            .map(|said| said.clone())
            .unwrap_or_default()
    }

    /// Each thing the run waited for before it could begin, and nothing for each end of a wait.
    #[must_use]
    pub fn waited(&self) -> Vec<Option<String>> {
        self.waited
            .lock()
            .map(|waited| waited.clone())
            .unwrap_or_default()
    }

    /// Every line heard so far, each with what the watched thing answered as it was said.
    #[must_use]
    pub fn said_while(&self) -> Vec<(String, bool)> {
        let seen = self
            .seen
            .lock()
            .map(|seen| seen.clone())
            .unwrap_or_default();
        self.said().into_iter().zip(seen).collect()
    }

    /// Every line of a pull handed on so far.
    #[must_use]
    pub fn pull_lines(&self) -> Vec<String> {
        self.pulled
            .lock()
            .map(|pulled| pulled.clone())
            .unwrap_or_default()
    }

    /// Every arrival told so far: the member, the ask and the title.
    #[must_use]
    pub fn arrivals(&self) -> Vec<[String; 3]> {
        self.arrived
            .lock()
            .map(|arrived| arrived.clone())
            .unwrap_or_default()
    }

    /// Every member let go of so far.
    #[must_use]
    pub fn removals(&self) -> Vec<String> {
        self.removed
            .lock()
            .map(|removed| removed.clone())
            .unwrap_or_default()
    }

    /// Every log line handed on so far.
    #[must_use]
    pub fn log_lines(&self) -> Vec<String> {
        self.logged
            .lock()
            .map(|logged| logged.clone())
            .unwrap_or_default()
    }
}

#[async_trait]
impl Narrator for Heard {
    async fn say(&self, said: &str) {
        say(self, said);
    }

    async fn waits(&self, waiting: Option<&str>) {
        crate::noted(&self.waited, waiting.map(str::to_owned));
    }

    async fn pulled(&self, line: &str) {
        crate::noted(&self.pulled, line.to_owned());
    }

    async fn logs_opened(&self) {
        opened(self);
    }

    async fn logged(&self, line: &LogLine) {
        logged(self, line);
    }

    async fn arrived(&self, arrival: &Arrival<'_>) {
        crate::noted(
            &self.arrived,
            [arrival.member, arrival.ask, arrival.title].map(str::to_owned),
        );
    }

    async fn removed(&self, member: &str) {
        crate::noted(&self.removed, member.to_owned());
    }
}

/// How `Heard` answers `say`.
fn say(fake: &Heard, said: &str) {
    if let Some(watched) = &fake.watching {
        crate::noted(&fake.seen, watched());
    }
    crate::noted(&fake.said, said.to_owned());
}

/// How `Heard` answers `logs_opened`.
fn opened(fake: &Heard) {
    if let Some(heeded) = &fake.opening {
        heeded();
    }
}

/// How `Heard` answers `logged`.
fn logged(fake: &Heard, line: &LogLine) {
    crate::noted(&fake.logged, line.line.clone());
    if let Some(heeded) = &fake.heeding {
        heeded();
    }
}

#[cfg(test)]
mod tests;
