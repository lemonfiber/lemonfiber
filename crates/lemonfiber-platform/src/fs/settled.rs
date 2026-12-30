//! The directories that are lemonfiber's own: its configuration, its data, the stack and where
//! its backups go.
//!
//! Each may itself be reached through a link its operator made, unless it lies beneath another of
//! them. That is resolved once, when the directory is settled, and nothing beneath it, another
//! directory of lemonfiber's included, is reached through a link at all.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// One directory of lemonfiber's.
struct Root {
    /// As it is named.
    named: PathBuf,
    /// Where it is, each link on the way to it resolved.
    real: PathBuf,
    /// Whether it has been there in this run.
    there: bool,
    /// The user it belonged to when it was first found there, where the platform names one.
    #[cfg(unix)]
    owner: Option<u32>,
}

/// The way to something beneath a directory of lemonfiber's, or to that directory.
pub(crate) struct Beneath {
    /// Where the directory is.
    pub(crate) real: PathBuf,
    /// The names from there, each an ordinary one.
    pub(crate) rest: PathBuf,
    /// Whether the directory has been there in this run.
    pub(crate) there: bool,
    /// The user it belongs to, where it has been there and the platform names one.
    #[cfg(unix)]
    pub(crate) owner: Option<u32>,
}

/// Every directory settled so far.
static ROOTS: Mutex<Vec<Root>> = Mutex::new(Vec::new());

fn roots() -> MutexGuard<'static, Vec<Root>> {
    ROOTS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Take `at` as a directory of lemonfiber's own, for the rest of the run. Where it leads is
/// read now and not again. One beneath a directory taken already is reached as anything beneath
/// that is, through no link, and one root is led to by a link it may not follow is not taken.
pub fn settle_root(at: &Path) {
    let Ok(named) = std::path::absolute(at) else {
        return;
    };
    if beneath_a_root(&named).is_some() {
        return;
    }
    #[cfg(unix)]
    let real = resolved(&named);
    #[cfg(not(unix))]
    let real = Some(as_far(&named));
    if let Some(real) = real {
        let found = std::fs::symlink_metadata(&real).ok();
        roots().push(Root {
            named,
            there: found.is_some(),
            #[cfg(unix)]
            owner: found.as_ref().and_then(super::owned).map(|owned| owned.uid),
            real,
        });
    }
}

/// Where `at` is, each link on the way to it that this writer may follow followed; nothing
/// where one stands on it that they may not.
#[cfg(unix)]
fn resolved(at: &Path) -> Option<PathBuf> {
    if rustix::process::geteuid().is_root() {
        return crate::beneath::led(at).ok();
    }
    Some(as_far(at))
}

/// `at` with each link on the way to it resolved, as far as it is there.
pub(super) fn as_far(at: &Path) -> PathBuf {
    let mut beyond: Vec<&OsStr> = Vec::new();
    let mut here = at;
    loop {
        if let Ok(real) = std::fs::canonicalize(here) {
            return beyond.iter().rev().fold(real, |real, name| real.join(name));
        }
        let (Some(name), Some(above)) = (here.file_name(), here.parent()) else {
            return at.to_path_buf();
        };
        beyond.push(name);
        here = above;
    }
}

/// The way to `at` through the nearest directory of lemonfiber's it is or lies beneath; nothing
/// where it lies beneath none, or steps back up.
pub(crate) fn way_to(at: &Path) -> Option<Beneath> {
    let at = std::path::absolute(at).ok()?;
    let roots = roots();
    let (root, rest) = roots
        .iter()
        .flat_map(|root| [(&root.named, root), (&root.real, root)])
        .filter_map(|(named, root)| Some((root, at.strip_prefix(named).ok()?)))
        .min_by_key(|(_, rest)| rest.components().count())?;
    rest.components()
        .all(|part| matches!(part, Component::Normal(_)))
        .then(|| Beneath {
            real: root.real.clone(),
            rest: rest.to_path_buf(),
            there: root.there,
            #[cfg(unix)]
            owner: root.owner,
        })
}

/// Where `at` is, where it is a directory of lemonfiber's or lies beneath one: the way to the
/// nearest such directory resolved, and the rest as it is named. Nothing where it lies beneath
/// none, or steps back up.
#[must_use]
pub fn beneath_a_root(at: &Path) -> Option<PathBuf> {
    way_to(at).map(|way| {
        if way.rest.as_os_str().is_empty() {
            way.real
        } else {
            way.real.join(way.rest)
        }
    })
}

/// The link that stands on the way to `at` or at its name: the first beneath a directory of
/// lemonfiber's where it lies beneath one, and otherwise the nearest to it.
pub(crate) fn link_towards(at: &Path) -> Option<PathBuf> {
    let link = |at: &PathBuf| std::fs::symlink_metadata(at).is_ok_and(|found| found.is_symlink());
    if let Some(way) = way_to(at) {
        let mut beneath: Vec<PathBuf> = way
            .rest
            .ancestors()
            .filter(|names| !names.as_os_str().is_empty())
            .map(|names| way.real.join(names))
            .collect();
        beneath.reverse();
        return beneath.into_iter().find(link);
    }
    at.ancestors().map(Path::to_path_buf).find(link)
}

/// Why nothing is reached through `link`, and what to do about it.
pub(crate) fn unfollowed(link: &Path) -> String {
    format!(
        "{} is a link, and lemonfiber follows none there: put what it leads to in its place, or \
         mount it there",
        link.display()
    )
}

/// Whether the directory of lemonfiber's that `at` is or lies beneath has been there in this run
/// and is not there now.
#[must_use]
pub fn vanished(at: &Path) -> bool {
    way_to(at).is_some_and(|way| {
        way.there
            && std::fs::symlink_metadata(&way.real)
                .is_err_and(|why| why.kind() == std::io::ErrorKind::NotFound)
    })
}

/// Keep that the directory `real` of lemonfiber's belongs to `owner`: as it was first found
/// there, or as it was given away.
#[cfg(unix)]
pub(crate) fn belongs(real: &Path, owner: u32) {
    for root in roots().iter_mut().filter(|root| root.real == real) {
        root.there = true;
        root.owner = Some(owner);
    }
}

#[cfg(test)]
mod tests;
