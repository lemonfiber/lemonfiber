//! Where what lemonfiber holds the services it runs to is kept: the operator's quality
//! choice, when each curator's quality profiles were last written, which subtitle
//! providers a subtitle finder is left without, what a subtitle fetch holds, and what
//! each automation's proof came to.

use std::path::PathBuf;

use super::{
    Paths, ANNOUNCE, ANNOUNCE_FILTERS, CROSS_SEED, QUALITY, QUALITY_SYNC, SUBTITLES,
    SUBTITLES_FETCH,
};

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

    /// Whether the torrent client refused the cross-seed tool's credential since its proof
    /// last saw it taken, and what that proof came to.
    #[must_use]
    pub fn cross_seed(&self) -> PathBuf {
        self.config.join(CROSS_SEED)
    }

    /// When each announce filter was loaded, and what the announce proof came to.
    #[must_use]
    pub fn announce(&self) -> PathBuf {
        self.config.join(ANNOUNCE)
    }

    /// The announce filters the operator made. Kept with configuration so a backup carries
    /// them.
    #[must_use]
    pub fn announce_filters(&self) -> PathBuf {
        self.config.join(ANNOUNCE_FILTERS)
    }
}
