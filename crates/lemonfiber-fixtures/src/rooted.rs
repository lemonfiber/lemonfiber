//! A confined disk lemonfiber writes to as root, over another disk.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use lemonfiber_ports::filesystem::{Confined, Fault};

use crate::over::{Answers, Over};

/// A disk on which everything is root's until it is handed over, and which keeps to whom
/// each path was handed.
pub type Rooted = Over<Handed>;

/// What was handed over, and what cannot be.
#[derive(Clone, Default)]
pub struct Handed {
    to: Arc<Mutex<BTreeMap<PathBuf, (u32, u32)>>>,
    refused: BTreeSet<PathBuf>,
    theirs: BTreeSet<PathBuf>,
}

impl Handed {
    /// The same, refusing to hand `path` over.
    #[must_use]
    pub fn refusing(mut self, path: &Path) -> Self {
        self.refused.insert(path.to_path_buf());
        self
    }

    /// The same, on which somebody but root can change the record `path`.
    #[must_use]
    pub fn not_roots_alone(mut self, path: &Path) -> Self {
        self.theirs.insert(path.to_path_buf());
        self
    }

    /// The user and group each path was handed to.
    #[must_use]
    pub fn all(&self) -> BTreeMap<PathBuf, (u32, u32)> {
        self.to
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Answers for Handed {
    fn rooted(&self, path: &Path, record: &Path) -> Option<bool> {
        Some(path.exists() && !self.all().contains_key(path) && !self.theirs.contains(record))
    }

    fn handed(&self, path: &Path, record: &Path, to: (u32, u32)) -> Option<Result<(), Fault>> {
        if self.refused.contains(path) {
            return Some(Err(Fault::new("it cannot be handed over")));
        }
        if self.rooted(path, record) == Some(true) {
            self.to
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(path.to_path_buf(), to);
        }
        Some(Ok(()))
    }
}

impl Rooted {
    /// `inner`, on which everything is root's but what `handed` holds and comes to hold.
    #[must_use]
    pub fn holding(inner: Arc<dyn Confined>, handed: Handed) -> Arc<Self> {
        Self::new(inner, handed)
    }
}
