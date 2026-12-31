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
use crate::ports::filesystem::{Fault, Readable};

/// What the copy of a secrets file is named for, after the file's own name.
const HELD: &str = "before";

/// What the record of a plugin being installed is named for, after its id.
const INSTALLING: &str = "installing";

/// What the record an install that was cut off kept is named for, after its plugin's id, while
/// another install of that plugin keeps its own.
const EARLIER: &str = "cut-off";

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

/// Each plugin a record is kept of while it is installed, by its id.
///
/// # Errors
///
/// Why the directory they are kept in could not be read.
pub(crate) fn installing(ctx: &Ctx) -> std::io::Result<Vec<String>> {
    let Some(files) = super::resolved::files_of(ctx) else {
        return Ok(Vec::new());
    };
    let entries = match std::fs::read_dir(files) {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut kept = Vec::new();
    for entry in entries {
        let at = entry?.path();
        let plugin = at.file_stem().and_then(std::ffi::OsStr::to_str);
        kept.extend(plugin.filter(|_| named(&at, INSTALLING)).map(str::to_owned));
    }
    kept.sort();
    Ok(kept)
}

/// The record kept of `plugin`, being installed: nothing where none is kept.
///
/// # Errors
///
/// Why one that is there could not be read.
pub(crate) fn recorded(ctx: &Ctx, plugin: &str) -> Result<Option<Installed>, String> {
    record_of(ctx, plugin)
        .filter(|at| at.exists())
        .map(|at| read(&at).map_err(|why| format!("{} could not be read: {why}", at.display())))
        .transpose()
}

/// What the file kept at `at` holds.
fn read<T: serde::de::DeserializeOwned>(at: &Path) -> std::io::Result<T> {
    Ok(serde_json::from_slice(&std::fs::read(at)?)?)
}

/// What is kept of the secrets file at `file`, about to be written with `variables`: what it
/// holds now, or what an install before this one that was never put back kept of it.
///
/// # Errors
///
/// Why what it holds could not be read.
pub(crate) fn of(file: &Path, variables: &[Variable]) -> std::io::Result<Vec<u8>> {
    let copy = copy_of(file);
    let mut before = if copy.exists() {
        read(&copy)?
    } else {
        Before {
            wrote: BTreeSet::new(),
            held: std::fs::read_to_string(file)?,
        }
    };
    let writes = variables.iter().map(|variable| variable.name.clone());
    before.wrote.extend(writes);
    Ok(serde_json::to_vec(&before)?)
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
    let files = super::resolved::files_of(ctx).unwrap_or_default();
    let copies: BTreeSet<PathBuf> = undos
        .iter()
        .map(|undo| PathBuf::from(&undo.target))
        .filter(|at| at.parent() == Some(files.as_path()) && named(at, HELD) && at.exists())
        .collect();
    for copy in copies {
        let file = copy.with_extension("");
        match put_back(ctx, &copy, (&file, &files)) {
            Ok(()) => {
                returned.files.insert(file);
            }
            Err(why) => returned.failed.push((copy, why.to_string())),
        }
    }
    returned
}

/// Write into the secrets file at `file`, beneath `files`, what the copy at `copy` keeps of it.
///
/// # Errors
///
/// Why either could not be read, or the file could not be written.
fn put_back(ctx: &Ctx, copy: &Path, (file, files): (&Path, &Path)) -> std::io::Result<()> {
    let before = read(copy)?;
    let confined = &ctx.seams.confined;
    let now = confined.bytes(file, files).map_err(faulted)?;
    let now = String::from_utf8(now.unwrap_or_default()).map_err(std::io::Error::other)?;
    let text = merged(&before, &now);
    confined
        .replaced(file, files, text.as_bytes(), Readable::Private)
        .map_err(faulted)
}

/// `fault`, as the failure of what met it.
fn faulted(fault: Fault) -> std::io::Error {
    std::io::Error::other(fault.message)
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

/// Set aside the record of `plugin` an install that was cut off kept, before another install of it
/// keeps its own; nothing where none is kept, where one is set aside already, or where the
/// register holds the plugin.
///
/// # Errors
///
/// Why it could not be set aside.
pub(crate) fn set_aside(ctx: &Ctx, plugin: &str) -> std::io::Result<()> {
    let registered = crate::app::plugins::read_or_empty(ctx);
    let Some(at) = record_of(ctx, plugin).filter(|_| registered.holds(plugin).is_none()) else {
        return Ok(());
    };
    let aside = at.with_extension(EARLIER);
    if aside.exists() || !at.exists() {
        return Ok(());
    }
    renamed(ctx, (&at, &aside))
}

/// Keep again each record [`set_aside`], where the install it was set aside for keeps none any
/// more: what the one before it left is still here.
///
/// # Errors
///
/// Why what is kept could not be listed, or one could not be kept again.
pub(crate) fn kept_again(ctx: &Ctx) -> std::io::Result<()> {
    let files = super::resolved::files_of(ctx).filter(|files| files.exists());
    let Some(files) = files else {
        return Ok(());
    };
    for name in lemonfiber_platform::fs::plain_files(&files, |_| false)? {
        let at = files.join(name);
        let record = at.with_extension(INSTALLING);
        if named(&at, EARLIER) && !record.exists() {
            renamed(ctx, (&at, &record))?;
        }
    }
    Ok(())
}

/// The file kept at `at` moved to `to`, both beside the secrets files, through no link and over
/// nothing.
///
/// # Errors
///
/// Why it could not be moved.
fn renamed(ctx: &Ctx, (at, to): (&Path, &Path)) -> std::io::Result<()> {
    let within = crate::within::directory_of(at);
    ctx.seams.confined.moved(at, to, within).map_err(faulted)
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
    if let Some(record) = record_of(ctx, &installed.plugin) {
        for at in [record.with_extension(EARLIER), record] {
            let _ = std::fs::remove_file(at);
        }
    }
}

/// Take away each file kept here that no change on the record names: what an install kept
/// whose run is on the record no longer.
pub(crate) fn swept(ctx: &Ctx) {
    let _ = kept_again(ctx);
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
