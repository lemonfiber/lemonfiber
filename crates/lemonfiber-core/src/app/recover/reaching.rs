//! Where a reversal writes and takes away.
//!
//! The journal is a file of the operator's, so what it names is their word, and root carries a
//! reversal out as well. A path it names is therefore reached only where it lies beneath one of
//! lemonfiber's own directories, and a directory of the data location only while it is empty.
//! Root takes away no directory but an empty one of lemonfiber's own that nothing else the journal
//! holds needs, since any other may be one of the system's.

use std::path::{Component, Path, PathBuf};

use super::refusing::Fault;
use super::Step;
use crate::config::{data_root_from_env, paths::Paths, store, DATA_ROOT_KEY};
use crate::journal::{Action, Undo};

/// Why a path is not written or taken away.
pub(super) const OUTSIDE: &str = "the journal names it, and it lies outside lemonfiber's own \
                                  directories, where a reversal changes nothing";

/// Why root leaves a directory outside lemonfiber's own ones.
const NOT_ITS_OWN: &str = "it lies outside lemonfiber's own directories, and root takes away none \
                           on the word of the journal: take it away yourself where it is yours";

/// Why root leaves one of lemonfiber's own directories, or one that holds one.
const A_ROOT: &str = "it is, or holds, one of the directories lemonfiber keeps everything in";

/// Why root leaves a directory another change is about.
const NEEDED: &str = "another change the journal holds still needs it";

/// A directory a reversal left where it is, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staying {
    /// Where it is.
    pub at: String,
    /// Why it stays.
    pub because: &'static str,
}

/// What a reversal may reach on the word of the journal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reach {
    /// The environment file.
    env_file: PathBuf,
    /// lemonfiber's own directories.
    own: Vec<PathBuf>,
    /// Where the operator keeps, or kept, what the stack downloads.
    data: Vec<PathBuf>,
    /// What the changes that are not reversed are about.
    needed: Vec<PathBuf>,
    /// Whether root carries it out.
    root: bool,
}

/// Whether root runs this.
fn by_root() -> bool {
    lemonfiber_platform::host::running_as().is_some_and(|(user, _)| user == 0)
}

/// Each path on this machine that putting `undo` back writes, moves or takes away.
fn about(undo: &Undo) -> Vec<PathBuf> {
    match &undo.action {
        Action::Delete { path }
        | Action::Rewind { path, .. }
        | Action::Withdraw { path, .. }
        | Action::Reseed { path, .. } => vec![path.into()],
        Action::MoveBack { from, to } => vec![from.into(), to.into()],
        _ => Vec::new(),
    }
}

impl Reach {
    /// Of an installation laid out as `paths`.
    #[must_use]
    pub fn of(paths: &Paths) -> Self {
        Self {
            env_file: paths.env_file(),
            own: vec![
                paths.config_dir().to_path_buf(),
                paths.data_dir().to_path_buf(),
                paths.stack(),
                paths.backups(),
            ],
            data: Vec::new(),
            needed: Vec::new(),
            root: by_root(),
        }
    }

    /// Of the environment file `env_file` with everything beside it.
    #[cfg(test)]
    pub(crate) fn beside(env_file: &Path) -> Self {
        Self {
            env_file: env_file.to_path_buf(),
            own: env_file
                .parent()
                .map(Path::to_path_buf)
                .into_iter()
                .collect(),
            data: Vec::new(),
            needed: Vec::new(),
            root: by_root(),
        }
    }

    /// The same with the directory `project`, where the stack is kept, among lemonfiber's own.
    #[must_use]
    pub(crate) fn with_project(mut self, project: Option<PathBuf>) -> Self {
        self.own.extend(project);
        self
    }

    /// The same, `standing` being what would put back each change that stays as it is.
    #[must_use]
    pub(crate) fn beside_what(mut self, standing: &[Undo]) -> Self {
        self.needed.extend(standing.iter().flat_map(about));
        self
    }

    /// The same as root has it.
    #[cfg(test)]
    pub(crate) const fn with_root(mut self) -> Self {
        self.root = true;
        self
    }

    /// Why root leaves the directory `path`; nothing where it takes it away.
    fn staying(&self, path: &Path) -> Option<&'static str> {
        if self.own.iter().any(|own| own.starts_with(path)) {
            return Some(A_ROOT);
        }
        if !self.holds(path) {
            return Some(NOT_ITS_OWN);
        }
        let stands = |at: &Path| std::fs::symlink_metadata(at).is_ok();
        let needed = self
            .needed
            .iter()
            .any(|needed| needed.starts_with(path) && stands(needed));
        needed.then_some(NEEDED)
    }

    /// The same with the data location `data`.
    #[must_use]
    pub(crate) fn with_data(mut self, data: Option<PathBuf>) -> Self {
        self.data.extend(data);
        self
    }

    /// The same with the data location the environment file names now, and each that `undos`
    /// say it named before.
    pub(super) fn told_by(&self, undos: &[Undo]) -> Self {
        let kept = store::read(&self.env_file).unwrap_or_default();
        let told = undos.iter().filter_map(|undo| match &undo.action {
            Action::Restore { key, wrote, .. } if key == DATA_ROOT_KEY => Some(wrote.into()),
            _ => None,
        });
        let mut whole = self.clone().with_data(data_root_from_env(&kept));
        whole.data.extend(told);
        whole
    }

    /// The environment file.
    pub(super) fn env_file(&self) -> &Path {
        &self.env_file
    }

    /// Whether `path` lies beneath one of lemonfiber's own directories, by its name alone: the
    /// way there is walked through no link when it is written.
    pub(super) fn holds(&self, path: &Path) -> bool {
        plainly(path)
            && self
                .own
                .iter()
                .any(|own| path != own.as_path() && path.starts_with(own))
    }

    /// Whether `path` is the data location, lies beneath it, or is on the way to it.
    fn leads_to_data(&self, path: &Path) -> bool {
        plainly(path)
            && self
                .data
                .iter()
                .any(|data| data.starts_with(path) || path.starts_with(data))
    }
}

/// Whether `path` is a whole one that never steps back up.
fn plainly(path: &Path) -> bool {
    path.is_absolute() && path.components().all(|part| part != Component::ParentDir)
}

/// Write a file back to what it held, where what lemonfiber wrote over it is still there.
///
/// A file already holding what putting it back would write is done, which is what makes
/// asking twice harmless; one that is gone is done too, since writing it back would bring
/// back a file something has since removed. Anything else was written by another hand
/// after this change, and is left exactly as it is.
///
/// # Errors
///
/// Where the file cannot be read or written, or is there and none of lemonfiber's.
pub(super) fn rewind(
    path: &Path,
    previous: &str,
    written: u32,
    reach: &Reach,
) -> Result<Step, Fault> {
    let not_rewound = |reason: String| Fault::NotRewound {
        path: path.to_path_buf(),
        reason,
    };
    if !reach.holds(path) {
        return match std::fs::symlink_metadata(path) {
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(Step::Done),
            _ => Err(not_rewound(OUTSIDE.to_owned())),
        };
    }
    let holds = match lemonfiber_platform::fs::text(path) {
        Ok(holds) => holds,
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(Step::Done),
        Err(why) => return Err(not_rewound(why.to_string())),
    };
    if holds == previous {
        return Ok(Step::Done);
    }
    if crate::app::bounded::written(&holds) != written {
        return Ok(Step::TheirsNow(path.display().to_string()));
    }
    store::write(path, previous).map_err(|failure| not_rewound(failure.to_string()))?;
    if path.file_name() == Some(std::ffi::OsStr::new(crate::project::FILE)) {
        let record = crate::app::bounded::record_beside(&reach.env_file);
        let mut kept: crate::materialised::Materialised = crate::app::record::kept(Some(&record));
        kept.record(crate::project::FILE, crate::app::bounded::written(previous));
        let _ = crate::app::record::keep(Some(&record), &kept);
    }
    Ok(Step::Done)
}

/// Remove a directory apply made, treating one already gone as already undone.
///
/// Only ever an empty directory — apply records a directory the moment it makes it, before anything
/// is put inside — so a plain [`lemonfiber_platform::fs::remove_directory`] is right: it removes
/// the empty directory and refuses to walk into a populated one, so an operator's own location is
/// never emptied by a reversal. A directory a stop left unmade is not there, and needs nothing
/// done.
///
/// # Errors
///
/// Where it cannot be removed, or is there and none of lemonfiber's.
pub(super) fn remove(path: &Path, reach: &Reach) -> Result<Step, Fault> {
    // A directory or a file, because both are things lemonfiber makes: an apply makes
    // the data root, and an install writes the project. `remove_dir` on a file refuses
    // with *not a directory*, which would read to an operator as a reversal that could
    // not carry on rather than as a file that is still there.
    let found = std::fs::symlink_metadata(path);
    let directory = found.as_ref().is_ok_and(std::fs::Metadata::is_dir);
    let staying = reach.staying(path).filter(|_| directory && reach.root);
    if let Some(because) = staying {
        return Ok(Step::Staying(Staying {
            at: path.display().to_string(),
            because,
        }));
    }
    if found.is_ok() && !reach.holds(path) && !(directory && reach.leads_to_data(path)) {
        return Err(Fault::NotRemoved {
            path: path.to_path_buf(),
            reason: OUTSIDE.to_owned(),
        });
    }
    let taken = if directory {
        lemonfiber_platform::fs::remove_directory(path)
    } else {
        lemonfiber_platform::fs::remove_file(path)
    };
    match taken {
        Ok(()) => Ok(Step::Done),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Step::Done),
        // Not a failure and not something to force. A directory lemonfiber made and
        // something else has since filled is shared — two plugins keep their documents
        // in one — and taking it would take the other's with it. Named and left.
        Err(err) if err.kind() == std::io::ErrorKind::DirectoryNotEmpty => {
            Ok(Step::StillHolding(path.display().to_string()))
        }
        Err(err) => Err(Fault::NotRemoved {
            path: path.to_path_buf(),
            reason: err.to_string(),
        }),
    }
}

#[cfg(test)]
mod tests;
