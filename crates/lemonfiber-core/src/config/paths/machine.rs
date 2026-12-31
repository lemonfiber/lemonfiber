//! Where what this machine does on its own is kept: whether the operator asked for the
//! stack to come back after a restart, which restart was last acted on, what each
//! run-and-exit service's runs left, and what each hosted job keeps of its wakes.

use std::path::PathBuf;

use super::{Paths, AUTOSTART, BOOT, GUARD_STOPPED, RUN_LOCKS, SCHEDULED, WAKES};

impl Paths {
    /// The operator's autostart answer: whether they asked for the stack to come
    /// back after this machine restarts. Kept with configuration rather than as a
    /// setting in the environment file, because the environment file is handed to
    /// Compose as it stands and this is not a thing Compose has any use for — and
    /// kept at all because an answer gathered at setup and then discarded leaves
    /// the operator believing they chose something they did not.
    #[must_use]
    pub fn autostart(&self) -> PathBuf {
        self.config.join(AUTOSTART)
    }

    /// Which restart of this machine lemonfiber last acted on.
    ///
    /// The observation half of autostart, kept apart from the answer beside it on
    /// purpose: one records what the operator asked for and the other records what
    /// this machine did, and a single file holding both is the `enabled-unverified`
    /// trap committed to disk — a record that cannot tell wanting from working.
    ///
    /// Kept with configuration rather than beside the stack because losing it is not
    /// free: a run that forgot which restart it had already acted on would verify the
    /// same boot again, and report a failure the operator was told about a week ago as
    /// though it had just happened.
    #[must_use]
    pub fn boot(&self) -> PathBuf {
        self.config.join(BOOT)
    }

    /// At which restart of this machine the guard stopped what ran over a data drive that was
    /// gone, until somebody starts the stack.
    #[must_use]
    pub fn guard_stopped(&self) -> PathBuf {
        self.config.join(GUARD_STOPPED)
    }

    /// What each run-and-exit service's runs left, one record per service. Kept with
    /// configuration because it is the only record of when a service last ran and how it
    /// ended, which is what tells a missed run from one that never came due.
    #[must_use]
    pub fn scheduled(&self) -> PathBuf {
        self.config.join(SCHEDULED)
    }

    /// The locks that keep each run-and-exit service from running twice, or while its files
    /// are copied or replaced. Apart from what its runs left, which a backup holds and a
    /// restore replaces: a lock replaced while it is held keeps nobody out.
    #[must_use]
    pub fn run_locks(&self) -> PathBuf {
        self.config.join(RUN_LOCKS)
    }

    /// What each hosted job keeps of its wakes, one record per job. Kept with
    /// configuration, beside what the jobs go by, so a job that can read its settings can
    /// say that it woke.
    #[must_use]
    pub fn wakes(&self) -> PathBuf {
        self.config.join(WAKES)
    }
}
