//! Where what lemonfiber holds the services it runs to is kept: the operator's quality
//! choice, when each curator's quality profiles were last written, which subtitle
//! providers a subtitle finder is left without, and what a subtitle fetch holds.

use std::path::PathBuf;

use super::{Paths, QUALITY, QUALITY_SYNC, SUBTITLES, SUBTITLES_FETCH};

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
    /// what each watched curator's library held when it was last read, and what each finder's
    /// last test fetch came to.
    #[must_use]
    pub fn subtitles(&self) -> PathBuf {
        self.config.join(SUBTITLES)
    }

    /// What a subtitle fetch holds while it runs, so a second fetch does not run beside it
    /// and a read can say one is running.
    #[must_use]
    pub fn subtitles_fetch(&self) -> PathBuf {
        self.config.join(SUBTITLES_FETCH)
    }
}
