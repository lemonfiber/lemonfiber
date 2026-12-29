//! Where what is installed of somebody else's is kept: the install record, what each
//! installed plugin is run with again, the release each service last wrote its data at, what its run proofs last came to, every answer its
//! adapter gave outside its contract, and the newest catalogue index this machine verified.

use std::path::PathBuf;

use super::{Paths, CATALOGUE, DATA_VERSIONS, NONCONFORMING, PLUGINS, RUN_VERDICTS, STARTING_KEPT};

impl Paths {
    /// The release each service was last started at on its data.
    #[must_use]
    pub fn data_versions(&self) -> PathBuf {
        self.config.join(DATA_VERSIONS)
    }

    /// Every answer an installed plugin's adapter gave outside its contract.
    #[must_use]
    pub fn nonconforming(&self) -> PathBuf {
        self.config.join(NONCONFORMING)
    }

    /// What each installed plugin is run with again: its manifest and its run proofs'
    /// starting files.
    #[must_use]
    pub fn plugin_starting(&self) -> PathBuf {
        self.config.join(STARTING_KEPT)
    }

    /// What each installed plugin's run proofs last came to.
    #[must_use]
    pub fn run_verdicts(&self) -> PathBuf {
        self.config.join(RUN_VERDICTS)
    }

    /// The newest plugin catalogue index this machine verified.
    #[must_use]
    pub fn catalogue(&self) -> PathBuf {
        self.config.join(CATALOGUE)
    }

    /// What is installed of somebody else's, and what installing each decided.
    ///
    /// Kept with configuration rather than beside the stack, and it is the record
    /// here with the least tolerance for being lost: every other one holds an answer
    /// that can be given again, and this one is the only memory that a stranger's
    /// service is on this machine at all. A restore that dropped it would leave every
    /// value a plugin set orphaned with nothing to name the owner, and a reading of
    /// what is installed confidently answering *nothing*.
    #[must_use]
    pub fn plugins(&self) -> PathBuf {
        self.config.join(PLUGINS)
    }
}
