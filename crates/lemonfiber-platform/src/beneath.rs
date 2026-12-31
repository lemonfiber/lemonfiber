//! Making, writing, reading, moving and removing beneath a directory somebody else can
//! write, never through a link.
//!
//! On Unix every step from the directory down is opened through the handle of the one
//! above it, refusing a link and refusing to wait, so a link put on the way between one
//! step and the next is refused rather than followed. The directory itself is reached as
//! `unix::reached` says: a directory of lemonfiber's own through the way resolved when it was
//! settled, and any other, where the writer is root, through no link but root's own. Windows
//! has no flag that refuses a link on the way, so each step there is looked at first and
//! refused where it is one.
//!
//! What a caller means by a refusal is its own: every operation here answers with a
//! [`Refusal`], which is the one refusal of something that is not a plain file of the
//! directory's own, a file larger than a read allows, or the platform's words for
//! anything else.

use std::ffi::{OsStr, OsString};
use std::hash::{BuildHasher as _, Hasher as _, RandomState};
use std::path::{Component, Path};

use crate::fs::{OWNER_DIRECTORY, OWNER_FILE, SHARED_DIRECTORY, SHARED_FILE};

/// Why an operation beneath a directory was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The path is a link, leads outside the directory, or is not a plain file.
    Escaped,
    /// The file is larger than the limit it was read with, which this carries, in bytes.
    Larger(u64),
    /// Anything else, in words.
    Said(String),
}

/// Where a path lies beneath a directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lies {
    /// Beneath it, reached through no link.
    Plain,
    /// Nothing is there.
    Absent,
    /// A link stands on the way, or the path is not beneath it at all.
    Escaped,
}

/// What a file and the directories above it are made with, and whose they must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kept {
    /// The mode a file is made with and held to.
    pub file: u32,
    /// The mode a directory is made with.
    pub directory: u32,
    /// Whether every directory on the way must be the writer's own.
    pub owned: bool,
}

impl Kept {
    /// Readable by its owner alone, in directories of the owner's own.
    pub const OWNER: Self = Self {
        file: OWNER_FILE,
        directory: OWNER_DIRECTORY,
        owned: true,
    };

    /// Readable by its owner alone, in directories of anybody's.
    pub const PRIVATE: Self = Self {
        file: OWNER_FILE,
        directory: OWNER_DIRECTORY,
        owned: false,
    };

    /// Readable by anybody.
    pub const SHARED: Self = Self {
        file: SHARED_FILE,
        directory: SHARED_DIRECTORY,
        owned: false,
    };
}

/// What an entry of a directory being copied is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A plain file.
    File,
    /// A directory.
    Directory,
    /// A link.
    Link,
    /// Anything else.
    Other,
}

/// What stands at a name in a directory a service keeps its own files in, where it is copied.
#[derive(Debug)]
pub enum Taken {
    /// A plain file, opened to be read.
    File {
        /// The file.
        file: std::fs::File,
        /// Whether it is root's, in a directory of somebody else's.
        roots: bool,
    },
    /// A file another name leads to that root does not copy.
    Another,
}

/// One entry of a directory being copied, as it was looked at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inside {
    /// Its name there.
    pub name: OsString,
    /// What it is, no link followed.
    pub kind: Kind,
    /// How many bytes it holds, where it is a file.
    pub bytes: u64,
}

/// The names `path` is made of below `within`, refused where it is not beneath it or
/// steps back up out of it.
///
/// # Errors
///
/// Where `path` does not lie beneath `within` by its names alone.
pub fn steps<'a>(path: &'a Path, within: &Path) -> Result<Vec<&'a OsStr>, Refusal> {
    let rest = path
        .strip_prefix(within)
        .map_err(|_| outside(path, within))?;
    rest.components()
        .map(|part| match part {
            Component::Normal(name) => Ok(name),
            _ => Err(outside(path, within)),
        })
        .collect()
}

/// The last name of `path` beneath `within` and the names of the directories above it.
fn ends<'a>(path: &'a Path, within: &Path) -> Result<(&'a OsStr, Vec<&'a OsStr>), Refusal> {
    let mut names = steps(path, within)?;
    let last = names.pop().ok_or_else(|| {
        Refusal::Said(format!(
            "{} names {} itself, and lemonfiber moves only what lies beneath it",
            path.display(),
            within.display()
        ))
    })?;
    Ok((last, names))
}

/// The refusal of a directory that does not lie beneath the one it is made in.
fn outside(path: &Path, within: &Path) -> Refusal {
    Refusal::Said(format!(
        "{} does not lie beneath {}, and lemonfiber makes its own directories only there",
        path.display(),
        within.display()
    ))
}

/// The refusal of moving `from` to `to`, saying `why`.
fn unmoved(from: &Path, to: &Path, why: &str) -> Refusal {
    Refusal::Said(format!(
        "{} was not moved to {}: {why}, and lemonfiber never moves through a link or over \
         something already there",
        from.display(),
        to.display()
    ))
}

/// The name a file is written under beside `name` before it is renamed over it.
fn staging(name: &OsStr) -> OsString {
    let mut staging = OsString::from(".");
    staging.push(name);
    staging.push(".writing");
    staging
}

/// The refusal of writing `path`.
fn unwritten(path: &Path, why: &str) -> Refusal {
    Refusal::Said(format!("{} was not written: {why}", path.display()))
}

/// The refusal of taking `path` away.
fn unremoved(path: &Path, why: &str) -> Refusal {
    Refusal::Said(format!("{} was not taken away: {why}", path.display()))
}

/// The refusal of reading `path`.
fn unread(path: &Path, why: &str) -> Refusal {
    Refusal::Said(format!("{} was not read: {why}", path.display()))
}

/// The refusal of writing what `names` lead to beneath `root`, saying `why`.
fn unpacked(root: &Path, names: &[&OsStr], why: &str) -> Refusal {
    let path = names
        .iter()
        .fold(root.to_path_buf(), |at, name| at.join(name));
    Refusal::Said(format!("{} was not written: {why}", path.display()))
}

/// How many letters [`unguessed`] draws.
const DRAWN: usize = 32;

/// Whether `name` is one [`unguessed`] gives for `begins`.
#[must_use]
pub fn drawn(name: &OsStr, begins: &str) -> bool {
    let rest = name.to_str().and_then(|name| name.strip_prefix(begins));
    rest.is_some_and(|rest| {
        rest.len() == DRAWN && rest.chars().all(|letter| letter.is_ascii_hexdigit())
    })
}

/// A name beginning with `begins` that nobody can tell beforehand.
fn unguessed(begins: &str) -> OsString {
    let drawn = [RandomState::new(), RandomState::new()].map(|state| {
        let mut hasher = state.build_hasher();
        hasher.write_u32(std::process::id());
        hasher.finish()
    });
    OsString::from(format!("{begins}{:016x}{:016x}", drawn[0], drawn[1]))
}

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::*;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(test)]
mod tests;
