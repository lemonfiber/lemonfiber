//! The machine itself: when it started, where its power comes from, and which processes
//! are still running on it.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lemonfiber_ports::machine::{Power, Running, Started, Supply};

/// A machine that says when it started and where its power comes from, or will not say.
pub struct Booted {
    /// When it started, in seconds since the epoch, where it says.
    pub at: Option<u64>,
    /// Where its power comes from, where it says.
    pub power: Option<Power>,
}

#[async_trait]
impl Started for Booted {
    async fn at(&self) -> Option<u64> {
        self.at
    }
}

#[async_trait]
impl Supply for Booted {
    async fn source(&self) -> Option<Power> {
        self.power
    }
}

/// A machine that says how long it has been awake, or how long it was away for, or neither.
pub struct Woken {
    /// When it started, in seconds since the epoch, where it says.
    pub at: Option<u64>,
    /// The seconds it has been awake since it started, where it says.
    pub awake: Option<u64>,
    /// The seconds it was not awake for, whatever stretch it is asked about, or why it
    /// does not say.
    pub away: Result<u64, String>,
}

#[async_trait]
impl Started for Woken {
    async fn at(&self) -> Option<u64> {
        self.at
    }

    async fn awake(&self) -> Option<u64> {
        self.awake
    }

    async fn not_awake(&self, _since: u64, _until: u64) -> Result<u64, String> {
        self.away.clone()
    }
}

/// Something done the first time a machine is asked whether a process is alive.
type Meanwhile = Box<dyn Fn() + Send + Sync>;

/// A machine answering whether a process is alive with each scripted answer in turn,
/// the last repeating once the rest are spent.
pub struct Living {
    answers: Vec<Option<bool>>,
    asked: Mutex<usize>,
    /// What happens the first time it is asked, before it answers.
    meanwhile: Option<Meanwhile>,
}

impl Living {
    /// A machine answering these, in order.
    #[must_use]
    pub fn saying(answers: &[Option<bool>]) -> Arc<Self> {
        Arc::new(Self {
            answers: answers.to_vec(),
            asked: Mutex::new(0),
            meanwhile: None,
        })
    }

    /// A machine answering these, in order, doing `meanwhile` the first time it is asked.
    #[must_use]
    pub fn meanwhile(
        answers: &[Option<bool>],
        meanwhile: impl Fn() + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            answers: answers.to_vec(),
            asked: Mutex::new(0),
            meanwhile: Some(Box::new(meanwhile)),
        })
    }

    /// How many times it was asked.
    #[must_use]
    pub fn times(&self) -> usize {
        self.asked.lock().map(|asked| *asked).unwrap_or_default()
    }
}

#[async_trait]
impl Running for Living {
    async fn alive(&self, _pid: u32) -> Option<bool> {
        alive(self, _pid)
    }
}

/// How `Living` answers `alive`.
fn alive(fake: &Living, _pid: u32) -> Option<bool> {
    let asked = fake
        .asked
        .lock()
        .map(|mut asked| {
            *asked += 1;
            *asked - 1
        })
        .unwrap_or_default();
    if asked == 0 {
        if let Some(meanwhile) = &fake.meanwhile {
            meanwhile();
        }
    }
    let last = fake.answers.len().saturating_sub(1);
    fake.answers.get(asked.min(last)).copied().flatten()
}
