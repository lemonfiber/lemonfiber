//! Where what lemonfiber records over time is kept: the record of viewing and the
//! metrics, each a file a day.

use std::path::PathBuf;

use super::Paths;

impl Paths {
    /// Where the record of viewing is kept: a file a day, and what the recorder keeps of
    /// itself.
    #[must_use]
    pub fn playback(&self) -> PathBuf {
        self.data.join("playback")
    }

    /// Where metrics are kept: a directory a target, each holding a file a day.
    #[must_use]
    pub fn metrics(&self) -> PathBuf {
        self.data.join("metrics")
    }
}
