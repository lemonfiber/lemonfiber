//! Where what lemonfiber holds the services it runs to is kept: the operator's quality
//! choice, when each curator's quality profiles were last written, and which subtitle
//! providers a subtitle finder is left without.

use std::path::PathBuf;

use super::{Paths, QUALITY, QUALITY_SYNC, SUBTITLES};

impl Paths {
    /// The operator's quality choice: which preset is in force, globally and per
    /// media type. Kept with configuration so a backup carries it, and so a later
    /// run applies the same choice rather than falling back to the default.
    #[must_use]
    pub fn quality(&self) -> PathBuf {
        self.config.join(QUALITY)
    }

    /// When lemonfiber last wrote, confirmed and rehearsed each curator's quality profiles.
    #[must_use]
    pub fn quality_sync(&self) -> PathBuf {
        self.config.join(QUALITY_SYNC)
    }

    /// Which subtitle providers lemonfiber leaves out of a subtitle finder's use, and why, and
    /// what each watched curator's library held when it was last read.
    #[must_use]
    pub fn subtitles(&self) -> PathBuf {
        self.config.join(SUBTITLES)
    }
}
