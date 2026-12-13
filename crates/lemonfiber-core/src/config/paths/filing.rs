//! Where the files the stack writes of its own words go: the support bundles and the
//! exports of the services' log lines.

use std::path::PathBuf;

use super::Paths;

impl Paths {
    /// Where support bundles are written for a caller that named no directory.
    ///
    /// Not the backups directory, though both hold a `.tar.gz`: retention prunes
    /// what it finds beside the backups, and a bundle left there would be deleted
    /// by a rule about how many backups to keep. Regenerable — a bundle is produced
    /// again by asking again.
    #[must_use]
    pub fn bundles(&self) -> PathBuf {
        self.data.join("support")
    }

    /// Where an export of the services' log lines the core read itself is written.
    ///
    /// Apart from the bundles, which a browser reads back by name as archives: an export
    /// is one text file. Regenerable — an export is written again by asking again.
    #[must_use]
    pub fn exports(&self) -> PathBuf {
        self.data.join("exports")
    }
}
