//! A confined disk on which one directory is another user's, over another disk.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_ports::filesystem::{Beneath, Confined, Fault, Lying, Readable};

/// A disk on which the directory `held` is another user's: making it as the writer's own
/// is refused, as the platform refuses it, and everything else is `inner`'s.
pub struct Foreign {
    inner: Arc<dyn Confined>,
    held: PathBuf,
}

impl Foreign {
    /// `inner`, with `held` another user's.
    #[must_use]
    pub fn holding(inner: Arc<dyn Confined>, held: PathBuf) -> Arc<Self> {
        Arc::new(Self { inner, held })
    }
}

impl Confined for Foreign {
    fn read(&self, path: &Path, within: &Path) -> Beneath {
        self.inner.read(path, within)
    }

    fn overwrite(&self, path: &Path, within: &Path, contents: &[u8]) -> Result<(), Fault> {
        self.inner.overwrite(path, within, contents)
    }

    fn written(
        &self,
        path: &Path,
        within: &Path,
        contents: &[u8],
        readable: Readable,
    ) -> Result<(), Fault> {
        self.inner.written(path, within, contents, readable)
    }

    fn lies(&self, path: &Path, within: &Path) -> Lying {
        self.inner.lies(path, within)
    }

    fn moved(&self, from: &Path, to: &Path, within: &Path) -> Result<(), Fault> {
        self.inner.moved(from, to, within)
    }

    fn made(&self, path: &Path, within: &Path, readable: Readable) -> Result<(), Fault> {
        if readable == Readable::Owner && path == self.held {
            return Err(Fault::new("it is somebody else's"));
        }
        self.inner.made(path, within, readable)
    }

    fn replaced(
        &self,
        path: &Path,
        within: &Path,
        contents: &[u8],
        readable: Readable,
    ) -> Result<(), Fault> {
        self.inner.replaced(path, within, contents, readable)
    }

    fn bytes(&self, path: &Path, within: &Path) -> Result<Option<Vec<u8>>, Fault> {
        self.inner.bytes(path, within)
    }

    fn removed(&self, path: &Path, within: &Path) -> Result<(), Fault> {
        self.inner.removed(path, within)
    }
}
