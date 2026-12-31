//! Handing a kept copy back to the engine, and holding what it unpacked to the copy.
//!
//! A copy goes back as the plain files and directories it holds, each with its owner, group
//! and mode, but for the set-user and set-group bits of a file: with its owner put back, one
//! from an archive could run as root for anybody on the machine.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::path::{Component, Path, PathBuf};

use tar::EntryType;

use super::entries::{is_reserved, Entry, Metered, Taken, Tree, RAISED};
use crate::copying::Meter;
use crate::ports::docker::TREES;

/// The mode a directory is given to be emptied by the user it is handed to.
const EMPTIED: u32 = 0o700;

/// Read what a kept archive `from` holds of `trees`, writing nothing, so that all of it is
/// known to be safe before any of it is handed to the engine. An entry of none of `trees` is
/// another part's, and is passed over.
///
/// # Errors
///
/// Where it cannot be read, and where an entry of `trees` climbs out of its directory or is
/// neither a file nor a directory.
pub fn read(from: &mut dyn Read, trees: &[Tree]) -> Result<Taken> {
    let mut taken = Taken::default();
    for entry in tar::Archive::new(from).entries()? {
        let entry = entry?;
        if let Some((kept, _)) = placed(&entry, trees)? {
            taken.entries.push(kept);
        }
    }
    Ok(taken)
}

/// Write what a kept archive `from` holds of `trees` into `into`, as the engine unpacks it.
///
/// # Errors
///
/// What [`read`] returns, and where `into` cannot be written.
pub fn given(
    from: &mut dyn Read,
    trees: &[Tree],
    into: &mut dyn Write,
    meter: &dyn Meter,
) -> Result<()> {
    let mut into = tar::Builder::new(into);
    for entry in tar::Archive::new(from).entries()? {
        let entry = entry?;
        let Some((kept, engines)) = placed(&entry, trees)? else {
            continue;
        };
        meter.writing(&kept.name.to_string_lossy());
        let mut header = plain(&kept, entry.header().mtime()?);
        let inner = entry;
        into.append_data(&mut header, engines, Metered { inner, meter })?;
    }
    into.finish()
}

/// Write every directory of `held` into `into` as one of `user` and `group` that they may
/// empty: who may write a directory may delete what is in it, whoever owns that.
///
/// # Errors
///
/// Where `into` cannot be written.
pub fn handed_over(
    held: &Taken,
    trees: &[Tree],
    (user, group): (u64, u64),
    into: &mut dyn Write,
) -> Result<()> {
    let mut into = tar::Builder::new(into);
    for directory in held.entries.iter().filter(|entry| entry.size.is_none()) {
        let Some(engines) = engines_name(&directory.name, trees)? else {
            continue;
        };
        let theirs = Entry {
            user,
            group,
            mode: EMPTIED,
            ..directory.clone()
        };
        into.append_data(&mut plain(&theirs, 0), engines, std::io::empty())?;
    }
    into.finish()
}

/// Write `bytes` into `into` as the content of `file`, one of `trees`' files, changed last at
/// `mtime`: its owner, group and mode stay as the copy put them back.
///
/// # Errors
///
/// Where `into` cannot be written.
pub fn replaced(
    file: &Entry,
    bytes: &[u8],
    trees: &[Tree],
    mtime: u64,
    into: &mut dyn Write,
) -> Result<()> {
    let mut into = tar::Builder::new(into);
    if let Some(engines) = engines_name(&file.name, trees)? {
        let mut header = plain(file, mtime);
        header.set_size(bytes.len() as u64);
        into.append_data(&mut header, engines, bytes)?;
    }
    into.finish()
}

/// The first thing about a staged copy that is not as the copy it was made from has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Differs {
    /// The path it lies under in the copy.
    pub name: PathBuf,
    /// What the copy has there.
    pub kept: String,
    /// What was found there.
    pub found: String,
}

/// Hold `found`, read back from where `kept` was unpacked, to `kept`: by name, size, owner,
/// group and mode, the set-user and set-group bits of a file expected to be gone, and nothing
/// there that is neither a file nor a directory.
#[must_use]
pub fn compared(kept: &Taken, found: &Taken) -> Option<Differs> {
    let by_name = |taken: &Taken, put_back: bool| -> BTreeMap<PathBuf, Said> {
        taken
            .entries
            .iter()
            .map(|entry| (entry.name.clone(), Said::of(entry, put_back)))
            .collect()
    };
    if let Some(link) = found.apart.first() {
        return Some(Differs {
            name: link.clone(),
            kept: said(None),
            found: "neither a file nor a directory".to_owned(),
        });
    }
    let (kept, found) = (by_name(kept, true), by_name(found, false));
    kept.keys()
        .chain(found.keys())
        .find(|name| kept.get(*name) != found.get(*name))
        .map(|name| Differs {
            name: name.clone(),
            kept: said(kept.get(name)),
            found: said(found.get(name)),
        })
}

/// What a comparison holds of one entry.
#[derive(Debug, PartialEq, Eq)]
struct Said {
    size: Option<u64>,
    user: u64,
    group: u64,
    mode: u32,
}

impl Said {
    /// What `entry` says, as it is after it was put back where `put_back`.
    const fn of(entry: &Entry, put_back: bool) -> Self {
        Self {
            size: entry.size,
            user: entry.user,
            group: entry.group,
            mode: if put_back {
                returned(entry)
            } else {
                entry.mode
            },
        }
    }
}

impl fmt::Display for Said {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (user, group, mode) = (self.user, self.group, self.mode);
        match self.size {
            Some(size) => write!(formatter, "a file of {size} bytes")?,
            None => formatter.write_str("a directory")?,
        }
        write!(formatter, " of {user}:{group} with mode {mode:04o}")
    }
}

/// What `entry` is, in words, or that there is none.
fn said(entry: Option<&Said>) -> String {
    entry.map_or_else(|| "nothing".to_owned(), ToString::to_string)
}

/// The mode `entry` is put back with.
const fn returned(entry: &Entry) -> u32 {
    if entry.is_raised() {
        entry.mode & !RAISED
    } else {
        entry.mode
    }
}

/// The header `entry` is handed to the engine under, last changed at `mtime`.
fn plain(entry: &Entry, mtime: u64) -> tar::Header {
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(
        entry
            .size
            .map_or(EntryType::Directory, |_| EntryType::Regular),
    );
    header.set_size(entry.size.unwrap_or_default());
    header.set_uid(entry.user);
    header.set_gid(entry.group);
    header.set_mode(returned(entry));
    header.set_mtime(mtime);
    header
}

/// What `entry` of a kept archive is and what the engine calls it, or nothing where it is of
/// none of `trees`.
fn placed<R: Read>(entry: &tar::Entry<'_, R>, trees: &[Tree]) -> Result<Option<(Entry, PathBuf)>> {
    let name = entry.path()?.into_owned();
    let Some(engines) = engines_name(&name, trees)? else {
        return Ok(None);
    };
    let header = entry.header();
    let size = match header.entry_type() {
        EntryType::Regular => Some(entry.size()),
        EntryType::Directory => None,
        other => return Err(refused(&name, &format!("is a {other:?}"))),
    };
    let kept = Entry {
        name,
        size,
        user: header.uid()?,
        group: header.gid()?,
        mode: header.mode()? & 0o7777,
    };
    Ok(Some((kept, engines)))
}

/// What the engine calls the entry a copy keeps as `name`, or nothing where it is of none of
/// `trees`.
fn engines_name(name: &Path, trees: &[Tree]) -> Result<Option<PathBuf>> {
    let found = trees.iter().enumerate().find_map(|(place, tree)| {
        let rest = name.strip_prefix(&tree.kept_as).ok()?;
        Some((place, rest))
    });
    let Some((place, rest)) = found else {
        return Ok(None);
    };
    if !rest
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err(refused(name, "climbs out of its directory"));
    }
    if is_reserved(rest) {
        return Err(refused(name, "has a name only a restore gives"));
    }
    let tree = Path::new(TREES).join(place.to_string());
    Ok(Some(if rest.as_os_str().is_empty() {
        tree
    } else {
        tree.join(rest)
    }))
}

/// The refusal of an entry no copy lemonfiber made holds.
fn refused(name: &Path, why: &str) -> Error {
    Error::new(
        ErrorKind::InvalidData,
        format!("the entry {} of the archive {why}", name.display()),
    )
}

#[cfg(test)]
mod tests;
