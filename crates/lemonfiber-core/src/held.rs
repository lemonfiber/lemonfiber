//! A service's own directories, read out of the engine with the owner and mode of each file, and
//! unpacked by it again.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use thiserror::Error;

use crate::copying::Meter;
use crate::ports::docker::{Owner, Trees, Unmoved};

pub mod entries;
pub mod passage;
pub mod returning;
pub mod still;

use entries::{Measured, copied};
use returning::Differs;
use still::unwritten;

/// One of a service's own directories: where it lies, and what a copy calls it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directory {
    /// Where it lies.
    pub at: PathBuf,
    /// What a copy calls it.
    pub kept_as: PathBuf,
}

/// A service and its own directories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    /// The service, in the project it runs in.
    pub owner: Owner,
    /// Its directories, in the order the engine is asked for them.
    pub directories: Vec<Directory>,
}

/// Why a copy was not made, or did not go back.
#[derive(Debug, Error)]
pub enum Refused {
    /// The engine did not hand over or unpack it, or it could not be read or written here.
    #[error(transparent)]
    Unmoved(#[from] Unmoved),
    /// What the engine unpacked is not what the copy holds.
    #[error("{} came back as {}, and was {} in the copy", .0.name.display(), .0.found, .0.kept)]
    Differs(Differs),
    /// A container that is not stopped may write a mount point.
    #[error(
        "{} is a mount point, and these containers still run and may write in it: {by}",
        .at.display()
    )]
    Written {
        /// The mount point.
        at: PathBuf,
        /// Each of the containers, by name.
        by: String,
    },
    /// Something could not be made, renamed or read at a path of this machine.
    #[error("{}: {why}", .at.display())]
    Here {
        /// The path.
        at: PathBuf,
        /// This machine's own words.
        why: String,
    },
}

impl Service {
    /// Where each directory lies.
    fn places(&self) -> Vec<PathBuf> {
        let directories = self.directories.iter();
        directories.map(|directory| directory.at.clone()).collect()
    }

    /// What a copy calls each directory.
    fn trees(&self) -> Vec<PathBuf> {
        let directories = self.directories.iter();
        directories
            .map(|directory| directory.kept_as.clone())
            .collect()
    }
}

/// What a copy of `service` comes to, copying nothing.
///
/// # Errors
///
/// Where the engine does not hand the directories over.
pub async fn measured(engine: &dyn Trees, service: &Service) -> Result<Measured, Unmoved> {
    let trees = service.trees();
    taking(engine, &service.owner, &service.places(), move |from| {
        entries::measured(from, &trees)
    })
    .await
}

/// Whether the directories of `service` hold anything, or any file where `files` are asked for.
///
/// # Errors
///
/// Where the engine does not hand the directories over.
pub async fn holds(engine: &dyn Trees, service: &Service, files: bool) -> Result<bool, Unmoved> {
    let trees = service.trees();
    taking(engine, &service.owner, &service.places(), move |from| {
        entries::holds(from, &trees, files)
    })
    .await
}

/// Copy `service` into `into` as it was `measured`, and give `into` back. The content of a
/// file with more than one name waits in `spool`, an empty directory of the caller's.
///
/// # Errors
///
/// Where the engine does not hand the directories over, where they are not what was measured
/// any more, and where `into` or `spool` cannot be written.
pub async fn keep<W: std::io::Write + Send + 'static>(
    engine: &dyn Trees,
    service: &Service,
    measured: Arc<Measured>,
    spool: PathBuf,
    mut into: tar::Builder<W>,
    meter: Arc<dyn Meter>,
) -> Result<tar::Builder<W>, Unmoved> {
    let trees = service.trees();
    taking(engine, &service.owner, &service.places(), move |from| {
        copied(from, &trees, &measured, &spool, &mut into, meter.as_ref())?;
        Ok(into)
    })
    .await
}

/// Have the engine hand `trees` of `owner` to `read`, and answer what it made of them.
async fn taking<T: Send + 'static>(
    engine: &dyn Trees,
    owner: &Owner,
    trees: &[PathBuf],
    read: impl FnOnce(&mut dyn Read) -> std::io::Result<T> + Send + 'static,
) -> Result<T, Unmoved> {
    let made = Arc::new(Mutex::new(None));
    let making = Arc::clone(&made);
    let taken = engine
        .read(
            owner,
            trees,
            Box::new(move |from| {
                let answer = read(from)?;
                if let Ok(mut making) = making.lock() {
                    *making = Some(answer);
                }
                Ok(())
            }),
        )
        .await;
    taken?;
    let answer = made.lock().ok().and_then(|mut made| made.take());
    answer.ok_or_else(|| Unmoved::Here {
        reason: "the engine ended without handing anything over".to_owned(),
    })
}

/// Delete each of `paths`, a directory of `owner`'s nothing needs any more, whoever owns what
/// is in it: the engine hands its directories to the user who owns the one it lies in, and who
/// may write a directory may empty it. Nothing is handed over that lies in a mount point a
/// container may write, and the engine is asked for a directory alone and never for
/// what a link leads to. Each that still stands afterwards is answered.
pub async fn deleted(engine: &dyn Trees, owner: &Owner, paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut standing = Vec::new();
    for path in paths {
        if std::fs::remove_dir_all(&path).is_ok() || std::fs::symlink_metadata(&path).is_err() {
            continue;
        }
        let above = crate::within::directory_of(&path);
        let is_still = unwritten(engine, above, |one| owner.runs(one))
            .await
            .is_ok();
        if !(is_still && is_itself(&path)) {
            standing.push(path);
            continue;
        }
        let handed = handed(engine, owner, &path).await;
        if handed.is_err() || std::fs::remove_dir_all(&path).is_err() {
            standing.push(path);
        }
    }
    standing
}

/// Whether `path` is a directory that lies where its name says, and no link to one.
fn is_itself(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
        && path
            .canonicalize()
            .ok()
            .zip(crate::within::directory_of(path).canonicalize().ok())
            .is_some_and(|(found, above)| found.parent() == Some(above.as_path()))
}

/// Hand every directory at and beneath `path` to the user who owns the one it lies in.
async fn handed(engine: &dyn Trees, owner: &Owner, path: &Path) -> Result<(), Unmoved> {
    let theirs = path
        .parent()
        .and_then(|above| std::fs::metadata(above).ok())
        .and_then(|above| lemonfiber_platform::fs::owned(&above))
        .map_or((0, 0), |above| (above.uid.into(), above.gid.into()));
    let trees = vec![PathBuf::from("discarded")];
    let (paths, called) = ([path.to_path_buf()], trees.clone());
    let held = taking(engine, owner, &paths, move |from| {
        entries::measured(from, &called)
    })
    .await?;
    engine
        .write(
            owner,
            &paths,
            Box::new(move |into| returning::handed_over(&held.taken, &trees, theirs, into)),
        )
        .await
}

#[cfg(test)]
mod tests;
