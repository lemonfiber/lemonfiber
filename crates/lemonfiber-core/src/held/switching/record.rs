//! Which entries a switch within a directory moves, kept from before its first rename to its
//! last in a file no service can write.

use std::ffi::{OsStr, OsString};
use std::io::{Error, ErrorKind, Read as _, Result};
use std::path::{Component, Path, PathBuf};

use lemonfiber_platform::fs::{private_directory, unfollowed_unwaiting, write_owner_only};
use serde::{Deserialize, Serialize};

use super::{gone, Place};

/// The entries a switch within a directory takes out of it and puts in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Record {
    pub(super) before: Vec<OsString>,
    pub(super) after: Vec<OsString>,
}

/// One switch under way: the directory it is of, and what it moves there.
#[derive(Debug, Serialize, Deserialize)]
struct Switching {
    at: PathBuf,
    moves: Record,
}

/// What the file `file` holds of a switch within `at`, where there is one.
///
/// # Errors
///
/// Where the file is a link, cannot be read, or names anything but an entry of a directory.
pub(super) fn of(file: &Path, at: &Path) -> Result<Option<Record>> {
    let found = held(file)?.into_iter().find(|one| one.at == at);
    Ok(found.map(|one| one.moves))
}

/// Keep `moves` as the switch within `at` in `file`, whole and flushed.
///
/// # Errors
///
/// What [`of`] returns, and where the file cannot be written.
pub(super) fn keep(file: &Path, at: &Path, moves: Record) -> Result<()> {
    let mut all = others(file, at)?;
    all.push(Switching {
        at: at.to_path_buf(),
        moves,
    });
    private_directory(crate::within::directory_of(file), true)?;
    write_owner_only(file, &serde_json::to_vec(&all)?)
}

/// Take the switch within `at` out of `file`, and the file away once it holds none.
///
/// # Errors
///
/// What [`keep`] returns.
pub(super) fn end(file: &Path, at: &Path) -> Result<()> {
    let all = others(file, at)?;
    if all.is_empty() {
        return gone(std::fs::remove_file(file));
    }
    write_owner_only(file, &serde_json::to_vec(&all)?)
}

/// Every switch `file` holds but the one within `at`.
fn others(file: &Path, at: &Path) -> Result<Vec<Switching>> {
    let mut all = held(file)?;
    all.retain(|one| one.at != at);
    Ok(all)
}

/// Every switch `file` holds, or none where it is not there.
fn held(file: &Path) -> Result<Vec<Switching>> {
    let opened = unfollowed_unwaiting(std::fs::OpenOptions::new().read(true)).open(file);
    let mut text = Vec::new();
    match opened {
        Ok(mut opened) => opened.read_to_end(&mut text)?,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let all: Vec<Switching> = serde_json::from_slice(&text)?;
    let mut names = all
        .iter()
        .flat_map(|one| one.moves.before.iter().chain(&one.moves.after));
    match names.find(|name| !is_entry(name)) {
        Some(name) => Err(Error::new(
            ErrorKind::InvalidData,
            format!(
                "{} names {}, which is no entry of a directory a switch moves",
                file.display(),
                Path::new(name).display()
            ),
        )),
        None => Ok(all),
    }
}

/// Whether `name` is one plain name, and none a switch gives.
fn is_entry(name: &OsStr) -> bool {
    let mut parts = Path::new(name).components();
    matches!(
        (parts.next(), parts.next()),
        (Some(Component::Normal(part)), None) if part == name
    ) && !Place::is_reserved(name)
}
