//! What root left among what belongs to somebody else.

use std::fs::Metadata;
use std::path::{Path, PathBuf};

use super::Owned;

/// Something of root's in a directory of somebody else's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Left {
    /// Where it stands.
    pub at: PathBuf,
    /// Whoever the directory it was left in belongs to.
    pub to: Owned,
    /// Whether it is a directory with nothing but root's own beneath it, so that it can be
    /// given back with everything in it.
    pub whole: bool,
}

/// One search for what is root's.
struct Search<'a> {
    /// What is neither looked into nor named.
    apart: &'a [PathBuf],
    /// Who a file belongs to, as it is read.
    whose: fn(&Metadata) -> Option<Owned>,
    /// The volume it stays on.
    volume: Option<u64>,
    /// What it found.
    found: Vec<Left>,
}

/// Everything of root's in a directory of somebody else's beneath the directory `at`, or `at`
/// itself, each with whoever that directory belongs to, as `whose` reads an owner. Each of
/// `apart`, and what is on another volume, is left out, and a directory it stands in is never
/// [`Left::whole`]; nor is one that could not be looked into. No link is followed.
#[must_use]
pub fn left_by_root(
    at: &Path,
    apart: &[PathBuf],
    whose: fn(&Metadata) -> Option<Owned>,
) -> Vec<Left> {
    let read = |at: &Path| std::fs::symlink_metadata(at).ok();
    let mut search = Search {
        apart,
        whose,
        volume: read(at).map(|meta| volume(&meta)),
        found: Vec::new(),
    };
    let above = at.parent().and_then(read).and_then(|meta| whose(&meta));
    search.looked(at, above);
    search.found.sort_by(|one, other| one.at.cmp(&other.at));
    search.found
}

impl Search<'_> {
    /// Look at `here`, in a directory that belongs to `above`, and beneath it; whether all of
    /// it is root's and none of it is left out.
    fn looked(&mut self, here: &Path, above: Option<Owned>) -> bool {
        let Some((meta, own)) = self.owner(here) else {
            return false;
        };
        let roots = own.uid == 0;
        let heir = if roots { above } else { Some(own) };
        let before = self.found.len();
        let mut whole = roots;
        if meta.is_dir() {
            let entries = std::fs::read_dir(here);
            whole &= entries.is_ok();
            for entry in entries.into_iter().flatten().flatten() {
                whole &= self.looked(&entry.path(), heir);
            }
        }
        if let Some(to) = heir.filter(|heir| roots && heir.uid != 0) {
            let beneath = if whole { before } else { self.found.len() };
            self.found.truncate(beneath);
            self.found.push(Left {
                at: here.to_path_buf(),
                to,
                whole: whole && meta.is_dir(),
            });
        }
        whole
    }

    /// What `here` is and whose, where it is not left out and can be read.
    fn owner(&self, here: &Path) -> Option<(Metadata, Owned)> {
        let meta = std::fs::symlink_metadata(here).ok()?;
        let looked = !self.apart.iter().any(|one| one == here);
        let own = (self.whose)(&meta).filter(|_| looked && self.volume == Some(volume(&meta)))?;
        Some((meta, own))
    }
}

/// The volume the file `meta` reads is on.
#[cfg(unix)]
fn volume(meta: &Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt as _;
    meta.dev()
}

/// One volume for all, where no owner is read either.
#[cfg(not(unix))]
fn volume(_meta: &Metadata) -> u64 {
    0
}

#[cfg(test)]
mod tests;
