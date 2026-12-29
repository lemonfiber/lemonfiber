//! Reading a small file somebody else's container can write, never past a directory.

use std::path::Path;

use super::FileSystem;

/// The most a file somebody else's container can write is read up to, in bytes.
///
/// Every file read this way is a small one a service keeps about itself — a key, a list
/// of routes, a page of settings — so a mebibyte is room to spare. A container that grows
/// one past it is refused rather than read into memory.
pub const READ_LIMIT: u64 = 1024 * 1024;

/// What reading a file somebody else's container can write came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Beneath {
    /// It is a plain file beneath the directory, and this is what it holds.
    Read(String),
    /// Nothing is there to read yet, or it could not be read — the ordinary case of a
    /// service that has not written it.
    Absent,
    /// Something is there and it is not a plain file of the directory's own: a link, a
    /// path that leads outside the directory, something that is not a file at all, or a
    /// file larger than [`READ_LIMIT`]. Refused, and worth saying, because it is either a
    /// mistake or an attempt.
    Escaped,
}

impl Beneath {
    /// What was read, for a reader with nothing to say about why nothing was.
    #[must_use]
    pub fn text(self) -> Option<String> {
        match self {
            Self::Read(text) => Some(text),
            Self::Absent | Self::Escaped => None,
        }
    }
}

/// The default confined read: resolve both, and read only where one lies beneath the
/// other.
pub(super) async fn read_beneath<F: FileSystem + ?Sized>(
    filesystem: &F,
    path: &Path,
    within: &Path,
) -> Beneath {
    let (Ok(root), Ok(resolved)) = (
        filesystem.canonicalize(within).await,
        filesystem.canonicalize(path).await,
    ) else {
        return Beneath::Absent;
    };
    if !resolved.starts_with(&root) {
        return Beneath::Escaped;
    }
    match filesystem.read(path).await {
        Some(text) if text.len() as u64 > READ_LIMIT => Beneath::Escaped,
        Some(text) => Beneath::Read(text),
        None => Beneath::Absent,
    }
}
