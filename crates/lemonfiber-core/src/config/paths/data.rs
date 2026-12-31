//! Where what lives beneath the data directory is kept: the materialised stack, a hosted
//! command's words, the storage check's baseline, each service's configuration, library
//! cleanup's plans, the backups, the copy running now and the version of each plugin its last
//! update replaced.

use std::path::PathBuf;

use super::Paths;
use crate::project::entry::services_config_dir;

impl Paths {
    /// The materialised stack: the project and every service's starting files, written
    /// where Compose reads them.
    #[must_use]
    pub fn stack(&self) -> PathBuf {
        self.data.join("stack")
    }

    /// Where a command this machine keeps running writes what it would otherwise
    /// have said on a terminal.
    ///
    /// Under the data directory rather than beside the settings, because it is
    /// regenerated output rather than something a backup should carry — and a
    /// month of a clock's words is not a thing to restore onto another machine.
    #[must_use]
    pub fn hosted(&self) -> PathBuf {
        self.data.join("hosted")
    }

    /// The baseline the storage check records, to notice when hardlinks stop
    /// working. Regenerable — losing it costs one run's history, nothing more.
    #[must_use]
    pub fn storage_state(&self) -> PathBuf {
        self.data.join("storage-state.json")
    }

    /// The per-service configuration directories the containers of the materialised stack
    /// mount.
    #[must_use]
    pub fn service_config(&self) -> PathBuf {
        services_config_dir(&self.stack())
    }

    /// Where library cleanup keeps the plans drawn, what the last apply came to and its
    /// last proof.
    #[must_use]
    pub fn cleanup(&self) -> PathBuf {
        self.data.join("cleanup")
    }

    /// Where backup archives are written.
    #[must_use]
    pub fn backups(&self) -> PathBuf {
        self.data.join("backups")
    }

    /// Where the backup or restore running now keeps its reading, and the lock that says it
    /// is still running. Outside every tree a capture takes and a restore replaces.
    #[must_use]
    pub fn copying(&self) -> PathBuf {
        self.data.join("copying")
    }

    /// The record of a restore from its first rename to its last step, which the next command
    /// settles it by where it was cut off. Outside every tree a restore replaces.
    #[must_use]
    pub fn restoring(&self) -> PathBuf {
        self.data.join("restoring.json")
    }

    /// The record of what a switch inside a mount point moves, from before its first rename to
    /// its last. No service can write here, and each can write its own directory.
    #[must_use]
    pub fn switching(&self) -> PathBuf {
        self.data.join("switching.json")
    }

    /// What the last restores put back that has not been healthy since. Outside every tree a
    /// restore replaces.
    #[must_use]
    pub fn awaited(&self) -> PathBuf {
        self.data.join("restored-awaited.json")
    }

    /// What the last restore still owes the services it put back. Outside every tree a capture
    /// takes and a restore replaces.
    #[must_use]
    pub fn restored(&self) -> PathBuf {
        self.data.join("restored.json")
    }

    /// Whom older accounts a restore brought back may not let in, until the media server is told:
    /// it and what leads the household to it start only after that. Outside every tree a capture
    /// takes and a restore replaces.
    #[must_use]
    pub fn household_owed(&self) -> PathBuf {
        self.data.join("household-owed.json")
    }

    /// What the last restore of the household's accounts came to. Outside every tree a capture
    /// takes and a restore replaces.
    #[must_use]
    pub fn household_restored(&self) -> PathBuf {
        self.data.join("household-restored.json")
    }

    /// Whom lemonfiber took out of the household and when. Outside every tree a capture takes
    /// and a restore replaces.
    #[must_use]
    pub fn removed(&self) -> PathBuf {
        self.data.join("removed.json")
    }

    /// Where the version of a plugin its last update replaced is kept, with its data, one
    /// directory for each plugin. Outside every tree a capture takes and a restore replaces.
    #[must_use]
    pub fn earlier(&self) -> PathBuf {
        self.data.join("plugin-earlier")
    }
}
