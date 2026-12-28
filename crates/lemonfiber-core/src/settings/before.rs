//! What an install keeps beside the secrets files until it is recorded, so putting it back
//! can return what it wrote over and take its containers off.
//!
//! Two files, each readable by its owner alone, written before the install writes a secrets
//! file and journalled as its own: what a secrets file already there held, with the name of
//! every variable the install writes into it, and the plugin's record, which the register
//! holds only once the install is done. Both go once the install is recorded or put back, and
//! one no change on the record names goes at the next start.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::app::Ctx;
use crate::journal::{Kind, Undo};
use crate::plugin::{Installed, Variable};
use crate::ports::filesystem::Readable;

/// What the copy of a secrets file is named for, after the file's own name.
const HELD: &str = "before";

/// What the record of a plugin being installed is named for, after its id.
const INSTALLING: &str = "installing";

/// What a secrets file held before an install wrote it.
#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Before {
    /// The name of every variable the install writes into it.
    wrote: BTreeSet<String>,
    /// What it held.
    held: String,
}

/// Where what the secrets file at `file` held is kept.
pub(crate) fn copy_of(file: &Path) -> PathBuf {
    let mut copy = file.as_os_str().to_owned();
    copy.push(".");
    copy.push(HELD);
    PathBuf::from(copy)
}

/// Where the record of `plugin` is kept while it is being installed.
pub(crate) fn record_of(ctx: &Ctx, plugin: &str) -> Option<PathBuf> {
    super::resolved::files_of(ctx).map(|files| files.join(format!("{plugin}.{INSTALLING}")))
}

/// The record kept of `plugin`, being installed: nothing where none is kept.
///
/// # Errors
///
/// Why one that is there could not be read.
pub(crate) fn recorded(ctx: &Ctx, plugin: &str) -> Result<Option<Installed>, String> {
    let Some(at) = record_of(ctx, plugin).filter(|at| at.exists()) else {
        return Ok(None);
    };
    read(&at)
        .map(Some)
        .map_err(|why| format!("{} could not be read: {why}", at.display()))
}

/// What the file kept at `at` holds.
fn read<T: serde::de::DeserializeOwned>(at: &Path) -> Result<T, String> {
    let held = std::fs::read(at).map_err(|why| why.to_string())?;
    serde_json::from_slice(&held).map_err(|why| why.to_string())
}

/// What is kept of the secrets file at `file`, about to be written with `variables`: what it
/// holds now, or what an install before this one that was never put back kept of it.
///
/// # Errors
///
/// Why what it holds could not be read.
pub(crate) fn of(file: &Path, variables: &[Variable]) -> Result<Vec<u8>, String> {
    let copy = copy_of(file);
    let mut before = if copy.exists() {
        read(&copy)?
    } else {
        Before {
            wrote: BTreeSet::new(),
            held: std::fs::read_to_string(file).map_err(|why| why.to_string())?,
        }
    };
    let writes = variables.iter().map(|variable| variable.name.clone());
    before.wrote.extend(writes);
    serde_json::to_vec(&before).map_err(|why| why.to_string())
}

/// What returning the secrets files a run wrote over came to.
#[derive(Debug, Default)]
pub(crate) struct Returned {
    /// Each file returned to what it held.
    pub(crate) files: BTreeSet<PathBuf>,
    /// Each that was not, by its copy, with why.
    pub(crate) failed: Vec<(PathBuf, String)>,
}

/// Each secrets file one of `undos` takes the copy of away, returned to what the copy keeps.
pub(crate) fn returned(ctx: &Ctx, undos: &[Undo]) -> Returned {
    let mut returned = Returned::default();
    let Some(files) = super::resolved::files_of(ctx) else {
        return returned;
    };
    let copies: BTreeSet<PathBuf> = undos
        .iter()
        .map(|undo| PathBuf::from(&undo.target))
        .filter(|at| at.parent() == Some(files.as_path()) && named(at, HELD) && at.exists())
        .collect();
    for copy in copies {
        let file = copy.with_extension("");
        let written = read(&copy).and_then(|before| {
            let now = match std::fs::read_to_string(&file) {
                Err(why) if why.kind() != std::io::ErrorKind::NotFound => {
                    return Err(why.to_string())
                }
                now => now.unwrap_or_default(),
            };
            ctx.seams
                .confined
                .replaced(
                    &file,
                    &files,
                    merged(&before, &now).as_bytes(),
                    Readable::Private,
                )
                .map_err(|fault| fault.message)
        });
        match written {
            Ok(()) => {
                returned.files.insert(file);
            }
            Err(why) => returned.failed.push((copy, why)),
        }
    }
    returned
}

/// Whether `at` is one of the files kept here that end in `ending`.
fn named(at: &Path, ending: &str) -> bool {
    at.extension().is_some_and(|held| held == ending)
}

/// The variable `line` sets, where it sets one.
fn variable(line: &str) -> Option<&str> {
    line.split_once('=').map(|(name, _)| name.trim())
}

/// The variable `line` sets, where it sets one the install that kept `before` did not write.
fn others<'a>(before: &Before, line: &'a str) -> Option<&'a str> {
    variable(line).filter(|name| !before.wrote.contains(*name))
}

/// What `before` held, each line as it was but one naming a variable the install did not
/// write that `now` holds otherwise, followed by each line `now` holds of a variable neither
/// knew.
fn merged(before: &Before, now: &str) -> String {
    let mut lines: Vec<&str> = before
        .held
        .lines()
        .map(|line| {
            others(before, line)
                .and_then(|name| now.lines().find(|one| variable(one) == Some(name)))
                .unwrap_or(line)
        })
        .collect();
    let since: Vec<&str> = now
        .lines()
        .filter(|line| {
            others(before, line)
                .is_some_and(|name| before.held.lines().all(|one| variable(one) != Some(name)))
        })
        .collect();
    let ended = before.held.ends_with('\n') || !since.is_empty();
    lines.extend(since);
    lines.join("\n") + if ended { "\n" } else { "" }
}

/// Take away what is kept for `installed`, recorded or gone.
pub(crate) fn discarded(ctx: &Ctx, installed: &Installed) {
    let Some(files) = super::resolved::files_of(ctx) else {
        return;
    };
    for placed in &installed.services {
        let file = super::resolved::file_in(&files, &placed.service);
        let _ = std::fs::remove_file(copy_of(&file));
    }
    let _ = record_of(ctx, &installed.plugin).map(std::fs::remove_file);
}

/// Take away each file kept here that no change on the record names: what an install kept
/// whose run is on the record no longer.
pub(crate) fn swept(ctx: &Ctx) {
    let journal = crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok());
    let (Some(journal), Some(files)) = (journal, super::resolved::files_of(ctx)) else {
        return;
    };
    let standing: BTreeSet<&str> = journal
        .changes()
        .iter()
        .filter_map(|change| match &change.kind {
            Kind::Made { path } => Some(path.as_str()),
            _ => None,
        })
        .collect();
    for kept in std::fs::read_dir(files).into_iter().flatten().flatten() {
        let at = kept.path();
        let ours = named(&at, HELD) || named(&at, INSTALLING);
        if ours && !standing.contains(at.display().to_string().as_str()) {
            let _ = std::fs::remove_file(at);
        }
    }
}

#[cfg(test)]
mod tests;
