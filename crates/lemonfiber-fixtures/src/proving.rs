//! An engine that runs an image's own program as a test scripts it.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lemonfiber_ports::program::{Ended, Joined, Program, Ran, Run, Unran};

/// The container every run is made in.
pub const CONTAINER: &str = "c0ffee00c0ffee11c0ffee22c0ffee33c0ffee44c0ffee55c0ffee66c0ffee77";

/// The machine the engine runs on.
pub const MACHINE: &str = "proving-host";

/// Answers every run the same way, or by its first argument where it is told to, once each
/// answer it was given to start with is spent, and keeps every run it was asked for.
pub struct Proving {
    answer: Result<Ran, Unran>,
    commanded: Vec<(String, Result<Ran, Unran>)>,
    first: Mutex<VecDeque<Result<Ran, Unran>>>,
    namespaces: Vec<(String, Result<Ran, Unran>)>,
    asked: Mutex<Vec<Run>>,
}

impl Proving {
    /// A run that exited with `exit`, having written `stdout`, as an engine answers it.
    ///
    /// # Errors
    ///
    /// Never: the run it answers was made and exited.
    pub fn exited(exit: i64, stdout: &str) -> Result<Ran, Unran> {
        Ok(Ran {
            ended: Ended::Exited(exit),
            stdout: stdout.as_bytes().to_vec(),
            container: CONTAINER.to_owned(),
        })
    }

    /// Every run exits with `exit`, having written `stdout`.
    #[must_use]
    pub fn exiting(exit: i64, stdout: &str) -> Arc<Self> {
        Self::answering(Self::exited(exit, stdout))
    }

    /// Every run is still going at its limit, having written `stdout`.
    #[must_use]
    pub fn overrunning(stdout: &str) -> Arc<Self> {
        Self::answering(Ok(Ran {
            ended: Ended::Overran,
            stdout: stdout.as_bytes().to_vec(),
            container: CONTAINER.to_owned(),
        }))
    }

    /// No engine answers.
    #[must_use]
    pub fn unreachable() -> Arc<Self> {
        Self::answering(Err(Unran::Unreachable {
            reason: "no engine in a test".to_owned(),
        }))
    }

    /// The fence image's `fence nftables` answered `held` and its `fence addresses` with
    /// one address of the engine's host, as an engine whose containers hold its rules
    /// answers them, and every other run as no engine answers.
    #[must_use]
    pub fn fencing() -> Arc<Self> {
        Self::commanded(
            vec![
                ("nftables", Self::exited(0, "held\n")),
                ("addresses", Self::exited(0, "192.168.65.254\n")),
            ],
            Err(Unran::Unreachable {
                reason: "no engine in a test".to_owned(),
            }),
        )
    }

    /// Each run joined to the network namespace of a container `addresses` names by its id
    /// writes the addresses given for it, and every other run is one no engine answers.
    #[must_use]
    pub fn addressed(addresses: &[(&str, &str)]) -> Arc<Self> {
        Arc::new(Self {
            first: Mutex::new(VecDeque::new()),
            answer: Err(Unran::Unreachable {
                reason: "no engine in a test".to_owned(),
            }),
            commanded: Vec::new(),
            namespaces: addresses
                .iter()
                .map(|(container, held)| ((*container).to_owned(), Self::exited(0, held)))
                .collect(),
            asked: Mutex::new(Vec::new()),
        })
    }

    /// Every run answered with `answer`.
    #[must_use]
    pub fn answering(answer: Result<Ran, Unran>) -> Arc<Self> {
        Self::commanded(Vec::new(), answer)
    }

    /// Each run whose first argument one of `commanded` names answered with its answer,
    /// and every other with `rest`.
    #[must_use]
    pub fn commanded(
        commanded: Vec<(&str, Result<Ran, Unran>)>,
        rest: Result<Ran, Unran>,
    ) -> Arc<Self> {
        Self::beginning(Vec::new(), commanded, rest)
    }

    /// The first runs answered with each of `first` in turn, and every run after them as
    /// [`Self::commanded`] answers it.
    #[must_use]
    pub fn beginning(
        first: Vec<Result<Ran, Unran>>,
        commanded: Vec<(&str, Result<Ran, Unran>)>,
        rest: Result<Ran, Unran>,
    ) -> Arc<Self> {
        Arc::new(Self {
            first: Mutex::new(first.into()),
            answer: rest,
            commanded: commanded
                .into_iter()
                .map(|(command, answer)| (command.to_owned(), answer))
                .collect(),
            namespaces: Vec::new(),
            asked: Mutex::new(Vec::new()),
        })
    }

    /// The answer `run`'s first argument is given, with `run` kept among those asked for.
    fn answering_to(&self, run: &Run) -> Result<Ran, Unran> {
        if let Ok(mut held) = self.asked.lock() {
            held.push(run.clone());
        }
        let first = self.first.lock().ok().and_then(|mut held| held.pop_front());
        if let Some(answer) = first {
            return answer;
        }
        let within = self.namespaces.iter().find(
            |(container, _)| matches!(&run.network, Joined::Namespace(id) if id == container),
        );
        if let Some((_, answer)) = within {
            return answer.clone();
        }
        self.commanded
            .iter()
            .find(|(command, _)| run.args.first() == Some(command))
            .map_or(&self.answer, |(_, answer)| answer)
            .clone()
    }

    /// Every run asked for, in order.
    #[must_use]
    pub fn asked(&self) -> Vec<Run> {
        self.asked
            .lock()
            .map(|held| held.clone())
            .unwrap_or_default()
    }
}

#[async_trait]
impl Program for Proving {
    async fn run(&self, run: &Run) -> Result<Ran, Unran> {
        self.answering_to(run)
    }

    async fn machine(&self) -> Result<Vec<String>, Unran> {
        self.answer.clone().map(|_| vec![MACHINE.to_owned()])
    }
}
