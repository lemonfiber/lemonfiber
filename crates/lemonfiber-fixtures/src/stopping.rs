//! Runners for what becomes of a program that is stopped.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lemonfiber_ports::process::{
    Emitted, Failure, Output, Progress, Runner, Stopped, Survivor, Traced,
};
use tokio::sync::mpsc::channel;

use crate::support::spoke;

/// A runner that runs nothing, and that could not end what the first operation it is handed
/// to started.
pub struct Leaving {
    left: Mutex<Vec<Survivor>>,
    noted: AtomicBool,
    /// What it finds that a run which is gone left running.
    traced: Traced,
}

impl Leaving {
    /// One that could not end `left`.
    #[must_use]
    pub fn these(left: &[Survivor]) -> Self {
        Self {
            left: Mutex::new(left.to_vec()),
            noted: AtomicBool::new(false),
            traced: Traced::default(),
        }
    }

    /// One that finds `traced` of a run that is gone, all of it running until
    /// [`Self::all_ended`].
    #[must_use]
    pub fn tracing(traced: Traced) -> Self {
        Self {
            left: Mutex::new(traced.running.clone()),
            noted: AtomicBool::new(true),
            traced,
        }
    }

    /// Everything it said was running has ended.
    pub fn all_ended(&self) {
        if let Ok(mut left) = self.left.lock() {
            left.clear();
        }
    }

    fn left(&self) -> Vec<Survivor> {
        self.left
            .lock()
            .map(|left| left.clone())
            .unwrap_or_default()
    }
}

#[async_trait]
impl Runner for Leaving {
    async fn run(&self, _argv: &[String]) -> Result<Output, Failure> {
        Err(Failure::NotFound {
            program: "nothing".to_owned(),
        })
    }

    fn under(&self, stopped: &Stopped) -> Option<Arc<dyn Runner>> {
        if !self.noted.swap(true, Ordering::Relaxed) {
            stopped.note(self.left());
        }
        None
    }

    async fn standing(&self, these: &[Survivor]) -> Vec<Survivor> {
        let left = self.left();
        let still = these.iter().filter(|one| left.contains(one));
        still.cloned().collect()
    }

    async fn started_by(&self, _run: u32, _since: u64) -> Traced {
        self.traced.clone()
    }
}

/// A runner that runs only what is never stopped, and answers it as having succeeded.
pub struct Apart;

#[async_trait]
impl Runner for Apart {
    async fn run(&self, _argv: &[String]) -> Result<Output, Failure> {
        Err(Failure::NotFound {
            program: "nothing".to_owned(),
        })
    }

    async fn run_apart(&self, _argv: &[String]) -> Result<Output, Failure> {
        Ok(spoke(""))
    }
}

/// A runner that runs one program of its own for each command holding a word, through the
/// runner it stands before, and answers every other command without running it.
pub struct Passing {
    /// The word.
    pub word: &'static str,
    /// The program run instead.
    pub program: Vec<String>,
    /// Whether what that program says is read as it says it.
    pub streamed: bool,
    /// What runs it.
    pub over: Arc<dyn Runner>,
}

impl Passing {
    fn asked(&self, argv: &[String]) -> bool {
        argv.iter().any(|word| word == self.word)
    }
}

#[async_trait]
impl Runner for Passing {
    async fn run(&self, argv: &[String]) -> Result<Output, Failure> {
        passed(self, argv).await
    }

    async fn stream(&self, argv: &[String]) -> Result<Emitted, Failure> {
        emitted(self, argv).await
    }

    fn under(&self, stopped: &Stopped) -> Option<Arc<dyn Runner>> {
        Some(Arc::new(Self {
            word: self.word,
            program: self.program.clone(),
            streamed: self.streamed,
            over: self.over.under(stopped)?,
        }))
    }

    async fn standing(&self, these: &[Survivor]) -> Vec<Survivor> {
        self.over.standing(these).await
    }
}

/// How [`Passing`] answers a run.
async fn passed(passing: &Passing, argv: &[String]) -> Result<Output, Failure> {
    if passing.asked(argv) {
        return passing.over.run(&passing.program).await;
    }
    Ok(spoke(""))
}

/// How [`Passing`] answers a stream.
async fn emitted(passing: &Passing, argv: &[String]) -> Result<Emitted, Failure> {
    if passing.streamed && passing.asked(argv) {
        return passing.over.stream(&passing.program).await;
    }
    let said = passed(passing, argv).await?;
    let (sender, receiver) = channel(1);
    let _ = sender.send(Progress::Ended(said.status)).await;
    Ok(Emitted::of(receiver))
}

#[cfg(test)]
mod tests;
