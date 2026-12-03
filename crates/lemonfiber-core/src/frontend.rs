//! Where the frontend comes from, and finding one file in it.
//!
//! The same shape as [`crate::stack`], for the same reason: the app ships inside
//! the binary so the common install has one thing to fetch and nothing to go
//! stale, and an operator building their own points at a directory instead.
//! Everything above this module stops being able to tell the difference.
//!
//! A path in, bytes out. There is no server here and there must not be one —
//! this crate cannot render and cannot listen, which is what keeps a surface a
//! rendering rather than a capability. What a browser is told a file *is*, and
//! which routes reach this at all, belong to whatever does the serving.
//!
//! Four decisions live here rather than in the surface, because all are about
//! the app rather than about HTTP. A path that climbs out of the directory is
//! refused instead of resolved. A path with a name led by a dot is refused too,
//! since that is a file the app's tree keeps for itself. A directory on disk serves
//! only the files it held when it was named, each by the name it lists, read through
//! no link and no larger than the operator allows. And a path naming no file at all
//! is the app itself, since its own router reads the path once the page is loaded.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use include_dir::Dir;
use lemonfiber_platform::beneath::{bytes, Refusal};

use kept::kept_by_the_tree;

/// The one file every built app has, and the answer to a path that names none.
const INDEX: &str = "index.html";

/// The flag of `lemonfiber ui` naming the largest file served from an app on disk, in
/// mebibytes.
pub const LARGEST_FLAG: &str = "largest-asset";

/// The largest file served from an app on disk where the operator names none, in
/// mebibytes.
pub const LARGEST_MIB: u64 = 64;

/// Bytes in a mebibyte.
const MIB: u64 = 1024 * 1024;

/// Where the frontend lemonfiber serves is read from.
#[derive(Debug, Clone, Copy)]
pub enum Source {
    /// The app compiled into this binary.
    Embedded(&'static Dir<'static>),
    /// A directory on disk, named by whoever is running lemonfiber.
    External(&'static Walked),
}

/// A directory on disk and the files in it that are the app's, listed once when it is
/// named.
///
/// What is served from it is a file listed here, read as it is when asked for, through
/// no link put on the way since and no larger than `largest`: a name the walk left out
/// is never read, nor a spelling the platform would resolve to a listed file, nor a file
/// added after the walk.
#[derive(Debug)]
pub struct Walked {
    /// The directory.
    root: PathBuf,
    /// Every plain file beneath it reached through no link, with no name led by a dot on
    /// the way, by its path within it.
    files: BTreeSet<PathBuf>,
    /// The largest file served from it, in mebibytes.
    largest: u64,
}

impl Walked {
    /// The directory this was walked from.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// What the listed file `within` holds now, read through no link on the way, where it
    /// is there and no larger than this app's files may be.
    fn read(&self, within: &Path) -> Result<Option<Vec<u8>>, Larger> {
        if !self.files.contains(within) {
            return Ok(None);
        }
        let limit = self.largest.saturating_mul(MIB);
        match bytes(&self.root.join(within), &self.root, limit) {
            Ok(read) => Ok(read),
            Err(Refusal::Larger(_)) => Err(Larger {
                path: within.to_path_buf(),
                mib: self.largest,
            }),
            Err(_) => Ok(None),
        }
    }
}

/// A file of an app on disk larger than its files may be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Larger {
    /// Where the file sits within the app.
    pub path: PathBuf,
    /// The largest a file of the app may be, in mebibytes.
    pub mib: u64,
}

impl Larger {
    /// What is said about it, naming the setting that serves a larger file.
    #[must_use]
    pub fn said(&self) -> String {
        format!(
            "{} is larger than the {} MiB a file of this app may be. Start lemonfiber ui \
             with a larger --{LARGEST_FLAG} to serve it.",
            self.path.display(),
            self.mib
        )
    }
}

/// One file of the app: what it is called, and what is in it.
///
/// The path travels with the bytes because it is what says how to read them. A
/// caller handed bytes alone would have to be told their type separately, and
/// two arguments that must agree eventually do not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    /// Where this file sits within the app.
    pub path: PathBuf,
    /// The file itself, borrowed from the binary or read from disk.
    pub bytes: Cow<'static, [u8]>,
}

impl Source {
    /// The app in the directory `root`, walked now and held for as long as the process
    /// runs, serving no file larger than `largest` mebibytes; a directory that cannot be
    /// walked holds no app.
    #[must_use]
    pub fn on_disk(root: PathBuf, largest: u64) -> Self {
        let files = lemonfiber_platform::fs::plain_files(&root, kept_by_the_tree)
            .map(BTreeSet::from_iter)
            .unwrap_or_default();
        Self::External(Box::leak(Box::new(Walked {
            root,
            files,
            largest,
        })))
    }

    /// The file a path asks for, or the app itself where it asks for no file.
    ///
    /// A path with an extension names a file: if it is not here, nothing is, and
    /// answering with the page instead would hand a script that asked for a
    /// stylesheet a document it cannot use. A path without one is a route the
    /// app's own router will read, so the app is the honest answer to it.
    ///
    /// # Errors
    ///
    /// [`Larger`] where the file is on disk and larger than this app's files may be.
    pub fn asset(self, asked: &str) -> Result<Option<Asset>, Larger> {
        let Some(within) = within(asked) else {
            return Ok(None);
        };
        if let Some(asset) = self.file(&within)? {
            return Ok(Some(asset));
        }
        if within.extension().is_some() {
            return Ok(None);
        }
        self.file(Path::new(INDEX))
    }

    /// Whether there is an app here at all.
    ///
    /// Asked before anything is served rather than discovered one missing file at
    /// a time, so a build carrying no app can say so once instead of answering
    /// every request with the same absence.
    #[must_use]
    pub fn holds_an_app(self) -> bool {
        !matches!(self.file(Path::new(INDEX)), Ok(None))
    }

    /// One file, exactly as named, however this app is stored.
    fn file(self, within: &Path) -> Result<Option<Asset>, Larger> {
        let bytes = match self {
            Self::Embedded(dir) => dir
                .get_file(within)
                .map(|file| Cow::Borrowed(file.contents())),
            Self::External(walked) => walked.read(within)?.map(Cow::Owned),
        };
        Ok(bytes.map(|bytes| Asset {
            path: within.to_path_buf(),
            bytes,
        }))
    }
}

/// Where a path lands within the app, or nothing where it leads outside it.
///
/// The rule about what a supplied name may reach is [`crate::within`]'s, shared
/// with the other caller that turns request text into a path beneath a directory
/// lemonfiber chose. What is decided here is what naming nothing means, which is
/// about the app rather than about paths: a path with no file in it is a route the
/// app's own router reads once the page is loaded, so the app is the answer. And a
/// name led by a dot is refused: it is a file the tree keeps for itself, such as
/// `.git` or `.gitattributes`, never one of the app's.
fn within(asked: &str) -> Option<PathBuf> {
    let path = crate::within::beneath(asked)?;
    if path
        .components()
        .any(|part| kept_by_the_tree(part.as_os_str()))
    {
        return None;
    }
    if path.as_os_str().is_empty() {
        return Some(PathBuf::from(INDEX));
    }
    Some(path)
}

mod kept;

#[cfg(test)]
mod tests;
