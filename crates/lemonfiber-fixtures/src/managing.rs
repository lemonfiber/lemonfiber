//! The programs a service manager is driven through, on each system lemonfiber hosts on.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use lemonfiber_ports::process::{Failure, Output, Runner};

use crate::support::{refused, spoke};

/// The words that start a job, one for each system.
const STARTS: [&str; 3] = ["bootstrap", "restart", "/Run"];

/// The words that end one, one for each system.
const ENDS: [&str; 3] = ["bootout", "disable", "/End"];

/// The words that ask who is signed in.
const ASKS_WHO: [&str; 2] = ["id", "whoami"];

/// The word that has a scheduler let go of a task.
const LETS_GO: &str = "/Delete";

/// The programs of one system, whose jobs run from the word that starts one to the word that
/// ends one.
pub struct Programs {
    running: &'static str,
    ended: AtomicBool,
    stuck: AtomicBool,
}

impl Programs {
    /// The programs of a system that says `running` of a job that runs.
    #[must_use]
    pub fn saying(running: &'static str) -> Arc<Self> {
        Arc::new(Self {
            running,
            ended: AtomicBool::new(true),
            stuck: AtomicBool::new(false),
        })
    }

    /// Whether every job goes on running whatever it is told, and none is let go.
    pub fn stick(&self, stuck: bool) {
        self.stuck.store(stuck, Ordering::SeqCst);
    }
}

#[async_trait]
impl Runner for Programs {
    async fn run(&self, argv: &[String]) -> Result<Output, Failure> {
        Ok(said(self, argv))
    }
}

/// What the programs answer to `argv`.
fn said(programs: &Programs, argv: &[String]) -> Output {
    let has = |words: &[&str]| argv.iter().any(|word| words.contains(&word.as_str()));
    let stuck = programs.stuck.load(Ordering::SeqCst);
    if has(&ASKS_WHO) {
        return spoke("501");
    }
    if stuck && has(&[LETS_GO]) {
        return refused("it is in use");
    }
    if has(&STARTS) {
        programs.ended.store(false, Ordering::SeqCst);
    } else if !stuck && has(&ENDS) {
        programs.ended.store(true, Ordering::SeqCst);
    }
    let ended = programs.ended.load(Ordering::SeqCst);
    spoke(if ended { "" } else { programs.running })
}
