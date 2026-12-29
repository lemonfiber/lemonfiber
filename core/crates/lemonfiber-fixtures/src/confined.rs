//! A confined disk holding a key for each of its services, over another disk.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use lemonfiber_ports::filesystem::{Beneath, Confined};

use crate::over::{Answers, Over};

/// A disk holding one key for each of its services, at the same file under each
/// service's directory wherever that is, and reading every other file as the disk beneath
/// does: for a stack whose directory a test cannot write.
pub type Keyed = Over<Keys>;

/// The key a [`Keyed`] disk holds, where it holds it, and for how many reads.
pub struct Keys {
    held: Vec<PathBuf>,
    key: String,
    reads: Option<AtomicUsize>,
}

impl Keyed {
    /// `inner`, holding `key` at `file` under the directory of each of `services`.
    #[must_use]
    pub fn holding(
        inner: Arc<dyn Confined>,
        services: &[&str],
        file: &str,
        key: &str,
    ) -> Arc<Self> {
        Self::new(
            inner,
            Keys {
                held: services
                    .iter()
                    .map(|service| Path::new(service).join(file))
                    .collect(),
                key: key.to_owned(),
                reads: None,
            },
        )
    }

    /// `inner`, holding `key` at `file` under the directory of `service` for only `reads`
    /// reads of it, and holding nothing there after.
    #[must_use]
    pub fn holding_for(
        inner: Arc<dyn Confined>,
        service: &str,
        file: &str,
        key: &str,
        reads: usize,
    ) -> Arc<Self> {
        Self::new(
            inner,
            Keys {
                held: vec![Path::new(service).join(file)],
                key: key.to_owned(),
                reads: Some(AtomicUsize::new(reads)),
            },
        )
    }
}

impl Keys {
    /// Whether one more read of a key is left.
    fn read_left(&self) -> bool {
        self.reads.as_ref().is_none_or(|reads| {
            reads
                .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                    left.checked_sub(1)
                })
                .is_ok()
        })
    }
}

impl Answers for Keys {
    fn read(&self, path: &Path) -> Option<Beneath> {
        if !self.held.iter().any(|held| path.ends_with(held)) {
            return None;
        }
        Some(if self.read_left() {
            Beneath::Read(self.key.clone())
        } else {
            Beneath::Absent
        })
    }
}
