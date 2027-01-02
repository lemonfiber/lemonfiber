//! Putting what was kept of a directory back in place of what is in it, around the directories
//! people put things in, which are neither moved nor written to.
//!
//! Nothing is remembered of how far it came: cut off anywhere, it is done over from the start.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{BufRead as _, BufReader, Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

/// Put what is in `from`, where it is there, in place of what is in the directory `at`, but each
/// of `spared`, by its path beneath `at`, that holds anything. A link standing where one of them
/// is, or on the way to it, stays as it is.
///
/// # Errors
///
/// Where `at` is reached through a link, or anything could not be read, moved or taken away.
pub(super) fn put(from: &Path, at: &Path, spared: &[PathBuf]) -> Result<()> {
    match at.symlink_metadata() {
        Ok(what) if what.is_dir() => {}
        Ok(_) => {
            return Err(Error::other("a link or a file stands in its place"));
        }
        Err(why) if why.kind() == ErrorKind::NotFound => {
            if names(from)?.is_empty() {
                return Ok(());
            }
            std::fs::create_dir_all(at)?;
        }
        Err(why) => return Err(why),
    }
    let coming = names(from)?;
    for name in names(at)? {
        let (here, comes) = (at.join(&name), coming.contains(&name));
        match beneath(&name, spared) {
            Within::Nothing => gone(&here)?,
            Within::Itself => {
                if comes && is_empty(&here)? {
                    std::fs::remove_dir(&here)?;
                }
            }
            Within::Some(deeper) => {
                if here.symlink_metadata()?.is_dir() {
                    put(&from.join(&name), &here, &deeper)?;
                    if !comes && is_empty(&here)? {
                        std::fs::remove_dir(&here)?;
                    }
                }
            }
        }
    }
    for name in coming {
        let to = at.join(&name);
        if !stands(&to)? {
            std::fs::rename(from.join(&name), &to)?;
        }
    }
    lemonfiber_platform::fs::sync_directory(at)
}

/// Put each of `directories`, by its path beneath `at`, that holds anything at the same path
/// beneath `into`, or at the first name beside it nothing has yet. One that holds what `coming`,
/// which goes in its place, holds there too stays.
///
/// # Errors
///
/// Where one could not be read or moved.
pub(super) fn set_aside(
    (at, coming): (&Path, &Path),
    into: &Path,
    directories: &[PathBuf],
) -> Result<()> {
    for one in directories {
        let from = at.join(one);
        if !stands(&from)? || is_empty(&from)? || is_alike(&from, &coming.join(one))? {
            continue;
        }
        let taken = put_aside(into, one)?.len();
        let to = named(into, one, taken);
        let above = to.parent().unwrap_or(into);
        lemonfiber_platform::fs::private_directory(above, true)?;
        std::fs::rename(&from, &to)?;
        lemonfiber_platform::fs::sync_directory(above)?;
    }
    Ok(())
}

/// Where the files of `one` are that were put beneath `into`, each time they were.
///
/// # Errors
///
/// Where that cannot be told.
pub(in crate::app::plugins::aside) fn put_aside(into: &Path, one: &Path) -> Result<Vec<PathBuf>> {
    let mut put = Vec::new();
    loop {
        let at = named(into, one, put.len());
        if !stands(&at)? {
            return Ok(put);
        }
        put.push(at);
    }
}

/// Where `one` goes beneath `into` where `taken` of it are there already.
fn named(into: &Path, one: &Path, taken: usize) -> PathBuf {
    if taken == 0 {
        into.join(one)
    } else {
        into.join(format!("{}-{}", one.display(), taken + 1))
    }
}

/// Whether anything stands at `at`, a link among it.
///
/// # Errors
///
/// Where that cannot be told.
fn stands(at: &Path) -> Result<bool> {
    match at.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(why) if why.kind() == ErrorKind::NotFound => Ok(false),
        Err(why) => Err(why),
    }
}

/// Whether `one` and `other` hold the same files and directories and nothing else, each file the
/// same bytes. A link is never the same as anything.
///
/// # Errors
///
/// Where either could not be read.
fn is_alike(one: &Path, other: &Path) -> Result<bool> {
    if !stands(other)? {
        return Ok(false);
    }
    let (here, there) = (one.symlink_metadata()?, other.symlink_metadata()?);
    if here.is_file() && there.is_file() {
        return Ok(here.len() == there.len() && has_the_same_bytes(one, other)?);
    }
    if !here.is_dir() || !there.is_dir() {
        return Ok(false);
    }
    let (mut mine, mut its) = (names(one)?, names(other)?);
    mine.sort();
    its.sort();
    if mine != its {
        return Ok(false);
    }
    for name in mine {
        if !is_alike(&one.join(&name), &other.join(&name))? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether the files `one` and `other` hold the same bytes.
///
/// # Errors
///
/// Where either could not be read.
fn has_the_same_bytes(one: &Path, other: &Path) -> Result<bool> {
    let (mut one, mut other) = (
        BufReader::new(File::open(one)?),
        BufReader::new(File::open(other)?),
    );
    loop {
        let (here, there) = (one.fill_buf()?, other.fill_buf()?);
        let many = here.len().min(there.len());
        if many == 0 {
            return Ok(here.is_empty() && there.is_empty());
        }
        if here.get(..many) != there.get(..many) {
            return Ok(false);
        }
        one.consume(many);
        other.consume(many);
    }
}

/// What of the directories people put things in one name in a directory holds.
enum Within {
    /// None of them.
    Nothing,
    /// It is one.
    Itself,
    /// These, by their path beneath it.
    Some(Vec<PathBuf>),
}

/// What of `spared` `name` holds.
fn beneath(name: &OsStr, spared: &[PathBuf]) -> Within {
    let deeper: Vec<PathBuf> = spared
        .iter()
        .filter_map(|one| one.strip_prefix(name).ok())
        .map(Path::to_path_buf)
        .collect();
    if deeper.is_empty() {
        return Within::Nothing;
    }
    if deeper.iter().any(|one| one.as_os_str().is_empty()) {
        return Within::Itself;
    }
    Within::Some(deeper)
}

/// Each name in the directory `at`: none where it is not there, or is no directory.
///
/// # Errors
///
/// Where that cannot be told, or the directory not be read.
fn names(at: &Path) -> Result<Vec<OsString>> {
    if !stands(at)? || !at.symlink_metadata()?.is_dir() {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for entry in std::fs::read_dir(at)? {
        names.push(entry?.file_name());
    }
    Ok(names)
}

/// Whether `at` is a directory, and no link to one, with nothing in it.
fn is_empty(at: &Path) -> Result<bool> {
    Ok(at.symlink_metadata()?.is_dir() && std::fs::read_dir(at)?.next().is_none())
}

/// Take `at` away with what it holds; a link goes, and nothing it leads to.
fn gone(at: &Path) -> Result<()> {
    if at.symlink_metadata()?.is_dir() {
        std::fs::remove_dir_all(at)
    } else {
        std::fs::remove_file(at)
    }
}

#[cfg(test)]
mod tests;
