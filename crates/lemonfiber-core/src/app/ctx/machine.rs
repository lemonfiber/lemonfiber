//! What a context asks this machine about itself through, and serves on it with.

use std::sync::Arc;

use super::Ctx;
use crate::listener::Listens;
use crate::ports::machine::{Running, Started, Supply};

impl Ctx {
    /// The same context, asking the given seam when this machine last started.
    ///
    /// So a test can drive the one decision that turns on it — whether this run is
    /// the first since a restart — without a machine that has actually restarted,
    /// which no test can arrange.
    #[must_use]
    pub fn with_started(mut self, started: Arc<dyn Started>) -> Self {
        self.started = started;
        self
    }

    /// The same context, asking the given seam whether a process is still running.
    ///
    /// So a test can drive both answers a claim's holder can give — still there, and
    /// gone — without starting a process or waiting for one to die.
    #[must_use]
    pub fn with_running(mut self, running: Arc<dyn Running>) -> Self {
        self.running = running;
        self
    }

    /// The same context, asking the given seam where the power comes from.
    ///
    /// For the reason above: the machine a test runs on is plugged into whatever it
    /// is plugged into, and both answers have to be exercised from it.
    #[must_use]
    pub fn with_power(mut self, power: Arc<dyn Supply>) -> Self {
        self.power = power;
        self
    }

    /// The same context, serving the address the stack's services reach the core at with the
    /// given sockets.
    ///
    /// The default serves nowhere, since the core has no sockets of its own: a run that has
    /// them says so.
    #[must_use]
    pub fn with_listening(mut self, listening: Arc<dyn Listens>) -> Self {
        self.listening = listening;
        self
    }
}
