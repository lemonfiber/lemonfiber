//! What root left among what belongs to somebody else.

use std::fs::Metadata;
use std::path::{Path, PathBuf};

use super::settled::as_far;
use super::{numbered, Owned};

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
    /// Whether another name leads to it as well: giving it away gives away what stands there.
    pub another: bool,
}

/// What looking for root's files came to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Looked {
    /// Everything of root's found, by where it stands.
    pub left: Vec<Left>,
    /// What could not be looked into, beneath nothing that was found. A directory of root's in
    /// one of root's is none of it: it has nobody to go back to.
    pub unread: Vec<PathBuf>,
    /// Where what was looked at is, each link on the way to it resolved. All else is named from
    /// there, so that nothing named is reached through a link.
    pub real: PathBuf,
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
    /// What it could not look into.
    unread: Vec<PathBuf>,
}

/// Everything of root's in a directory of somebody else's beneath the directory `at`, `at`
/// itself, or a directory above it, each with whoever the directory it is in belongs to, as
/// `whose` reads an owner; and what could not be looked into. Each of `apart`, and what is on
/// another volume, is left out, and a directory it stands in is never [`Left::whole`]; nor is
/// one that could not be looked into, one above `at`, or one with a file another name leads to.
/// `at` is looked at where it is, and no link beneath it is followed.
#[must_use]
pub fn left_by_root(at: &Path, apart: &[PathBuf], whose: fn(&Metadata) -> Option<Owned>) -> Looked {
    let real = as_far(at);
    let apart: Vec<PathBuf> = apart.iter().map(|one| as_far(one)).collect();
    let at = real.as_path();
    let mut search = Search {
        apart: &apart,
        whose,
        volume: std::fs::symlink_metadata(at).ok().map(|meta| volume(&meta)),
        found: Vec::new(),
        unread: Vec::new(),
    };
    let above = search.above(at);
    search.looked(at, above);
    let Search {
        found: mut left,
        mut unread,
        ..
    } = search;
    left.sort_by(|one, other| one.at.cmp(&other.at));
    unread.retain(|one| !left.iter().any(|left| one.starts_with(&left.at)));
    Looked { left, unread, real }
}

impl Search<'_> {
    /// Look at each directory above `at`, from the top; whoever what is made in the last of them
    /// belongs to. A volume mounted on the way is whoever's it says.
    fn above(&mut self, at: &Path) -> Option<Owned> {
        let mut ways: Vec<&Path> = at.ancestors().skip(1).collect();
        ways.reverse();
        let mut heir: Option<Owned> = None;
        let mut on = None;
        for way in ways {
            let Ok(meta) = std::fs::symlink_metadata(way) else {
                continue;
            };
            let crossed = on.replace(volume(&meta)) != Some(volume(&meta));
            let Some(own) = (self.whose)(&meta) else {
                continue;
            };
            match heir.filter(|heir| !crossed && own.uid == 0 && heir.uid != 0) {
                Some(to) => self.found.push(Left {
                    at: way.to_path_buf(),
                    to,
                    whole: false,
                    another: false,
                }),
                None => heir = Some(own),
            }
        }
        heir
    }

    /// Look at `here`, in a directory that belongs to `above`, and beneath it; whether all of
    /// it is root's and none of it is left out.
    fn looked(&mut self, here: &Path, above: Option<Owned>) -> bool {
        let Some((meta, own)) = self.owner(here) else {
            return false;
        };
        let roots = own.uid == 0;
        let heir = if roots { above } else { Some(own) };
        let before = self.found.len();
        let another = roots && !meta.is_dir() && numbered(here, &meta).links != 1;
        let mut whole = roots && !another;
        if meta.is_dir() {
            let entries = std::fs::read_dir(here).and_then(Iterator::collect::<Result<Vec<_>, _>>);
            if entries.is_err() {
                if heir.is_some_and(|heir| heir.uid != 0) {
                    self.unread.push(here.to_path_buf());
                }
                whole = false;
            }
            for entry in entries.into_iter().flatten() {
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
                another,
            });
        }
        whole
    }

    /// What `here` is and whose, where it is not left out and can be read.
    fn owner(&mut self, here: &Path) -> Option<(Metadata, Owned)> {
        if self.apart.iter().any(|one| one == here) {
            return None;
        }
        let meta = std::fs::symlink_metadata(here)
            .map_err(|why| {
                let there = why.kind() != std::io::ErrorKind::NotFound;
                self.unread.extend(there.then(|| here.to_path_buf()));
            })
            .ok()?;
        let own = (self.whose)(&meta).filter(|_| self.volume == Some(volume(&meta)))?;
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
