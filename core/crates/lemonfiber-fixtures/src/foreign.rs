//! A confined disk on which one directory is another user's, over another disk.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_ports::filesystem::{Confined, Fault};

use crate::over::{Answers, Over};

/// A disk on which one directory is another user's: making it, in any mode, is refused,
/// as the platform refuses it, and everything else is the disk beneath's.
pub type Foreign = Over<Held>;

/// The directory another user holds.
pub struct Held(PathBuf);

impl Answers for Held {
    fn made(&self, path: &Path) -> Option<Fault> {
        (path == self.0).then(|| Fault::new("it is somebody else's"))
    }
}

impl Foreign {
    /// `inner`, with `held` another user's.
    #[must_use]
    pub fn holding(inner: Arc<dyn Confined>, held: PathBuf) -> Arc<Self> {
        Self::new(inner, Held(held))
    }
}

#[cfg(test)]
mod tests;
