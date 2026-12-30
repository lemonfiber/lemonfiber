//! A confined disk over another, answering for itself only the calls a fake changes.

use std::path::Path;
use std::sync::Arc;

use lemonfiber_ports::filesystem::{Beneath, Confined, Fault, Lying, Readable};

/// What a disk over another answers for itself: an answer where it gives one, and none
/// where the call is the disk beneath's.
pub trait Answers: Send + Sync {
    /// What reading `path` answers, where this disk answers it.
    fn read(&self, _path: &Path) -> Option<Beneath> {
        None
    }

    /// Why making `path` fails, where this disk refuses it.
    fn made(&self, _path: &Path) -> Option<Fault> {
        None
    }

    /// Whether `path` is root's to hand over on the word of `_record`, where this disk
    /// answers it.
    fn rooted(&self, _path: &Path, _record: &Path) -> Option<bool> {
        None
    }

    /// What handing `path` to `_to` on the word of `_record` comes to, where this disk
    /// answers it.
    fn handed(&self, _path: &Path, _record: &Path, _to: (u32, u32)) -> Option<Result<(), Fault>> {
        None
    }
}

/// A disk answering as `answers` says where it answers, and as `inner` does everywhere
/// else.
pub struct Over<A> {
    inner: Arc<dyn Confined>,
    answers: A,
}

impl<A: Answers> Over<A> {
    /// `inner`, with `answers` answering over it.
    #[must_use]
    pub fn new(inner: Arc<dyn Confined>, answers: A) -> Arc<Self> {
        Arc::new(Self { inner, answers })
    }
}

impl<A: Answers> Confined for Over<A> {
    fn read(&self, path: &Path, within: &Path) -> Beneath {
        self.answers
            .read(path)
            .unwrap_or_else(|| self.inner.read(path, within))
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
        match self.answers.made(path) {
            Some(fault) => Err(fault),
            None => self.inner.made(path, within, readable),
        }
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

    fn rooted(&self, path: &Path, within: &Path, record: &Path) -> bool {
        self.answers
            .rooted(path, record)
            .unwrap_or_else(|| self.inner.rooted(path, within, record))
    }

    fn handed(
        &self,
        path: &Path,
        within: &Path,
        record: &Path,
        to: (u32, u32),
    ) -> Result<(), Fault> {
        self.answers
            .handed(path, record, to)
            .unwrap_or_else(|| self.inner.handed(path, within, record, to))
    }
}
