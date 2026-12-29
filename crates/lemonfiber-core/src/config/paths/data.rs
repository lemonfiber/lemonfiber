//! Where what lives beneath the data directory is kept: the materialised stack, a hosted
//! command's words, the storage check's baseline, each service's configuration, library
//! cleanup's plans, the backups and the copy running now.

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

    /// Where the data location was mounted at the last good start, to tell the drive from a
    /// mount point it left behind. Losing it costs that comparison until the next one.
    #[must_use]
    pub fn data_mount(&self) -> PathBuf {
        self.data.join("data-mount.json")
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
}
