//! A service's own directories, kept with the owner and mode of each file and put back
//! whole or not at all.
//!
//! What goes back stands complete beside what it replaces first and is held to the copy it was
//! made from, and every directory of an act is then switched by renames, or none is.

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
pub mod switching;

use entries::{copied, Measured, Taken, Tree};
use returning::Differs;
use still::unwritten;
use switching::{switch, Place, Switched, Unswitched};

/// One of a service's own directories: where it lies, and what a copy calls it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directory {
    /// Where it lies.
    pub place: Place,
    /// What a copy calls it and leaves out of it.
    pub tree: Tree,
}

/// A service and its own directories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Service {
    /// The service, in the project it runs in.
    pub owner: Owner,
    /// Its directories, in the order the engine is asked for them.
    pub directories: Vec<Directory>,
}

/// A kept archive, opened from its beginning each time it is read.
pub type Opening = Arc<dyn Fn() -> std::io::Result<Box<dyn Read>> + Send + Sync>;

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

impl Refused {
    /// A refusal over `at`, in the words of `error`.
    fn here(at: &Path, error: &std::io::Error) -> Self {
        Self::Here {
            at: at.to_path_buf(),
            why: error.to_string(),
        }
    }
}

impl Service {
    /// The service with each of its directories that is there, which is what can be copied.
    #[must_use]
    pub fn standing(&self) -> Self {
        self.with(|directory| directory.place.at().is_dir())
    }

    /// The service with each of its directories `keeping` answers yes to.
    fn with(&self, keeping: impl Fn(&Directory) -> bool) -> Self {
        Self {
            owner: self.owner.clone(),
            directories: self
                .directories
                .iter()
                .filter(|directory| keeping(directory))
                .cloned()
                .collect(),
        }
    }

    /// Hold that nothing writes a mount point of it.
    async fn unwritten(&self, engine: &dyn Trees) -> Result<(), Refused> {
        let places: Vec<Place> = self
            .directories
            .iter()
            .map(|directory| directory.place.clone())
            .collect();
        unwritten(engine, &places, |one| self.owner.runs(one)).await
    }

    /// Where each directory lies.
    fn places(&self) -> Vec<PathBuf> {
        self.directories
            .iter()
            .map(|directory| directory.place.at().to_path_buf())
            .collect()
    }

    /// Where the copy of each directory is staged.
    fn staged(&self) -> Vec<PathBuf> {
        self.directories
            .iter()
            .map(|directory| directory.place.staged())
            .collect()
    }

    /// What a copy calls each directory.
    fn trees(&self) -> Vec<Tree> {
        self.directories
            .iter()
            .map(|directory| directory.tree.clone())
            .collect()
    }
}

/// What a copy of `service` comes to, each of whose directories is there: nothing is copied, and
/// the engine is not asked for a service that has none.
///
/// # Errors
///
/// Where the engine does not hand the directories over.
pub async fn measured(engine: &dyn Trees, service: &Service) -> Result<Measured, Unmoved> {
    let trees = service.trees();
    if trees.is_empty() {
        return Ok(Measured::default());
    }
    taking(engine, &service.owner, &service.places(), move |from| {
        entries::measured(from, &trees)
    })
    .await
}

/// Everything the directories of `service` hold, what a switch left in them included, which no
/// copy takes.
///
/// # Errors
///
/// What [`measured`] returns.
pub(crate) async fn everything(engine: &dyn Trees, service: &Service) -> Result<Measured, Unmoved> {
    let trees = service.trees();
    taking(engine, &service.owner, &service.places(), move |from| {
        entries::everything(from, &trees)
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

/// The copy of a service, complete beside what it is to replace.
#[derive(Debug)]
pub struct Staged {
    /// The service, with only the directories the copy holds.
    pub service: Service,
    /// What the copy holds of it.
    pub kept: Taken,
    /// What an act that was cut off had replaced, and nobody may delete.
    pub earlier: Vec<PathBuf>,
    /// What nothing needs any more, left by such an act.
    pub discarded: Vec<PathBuf>,
    /// The moment it was staged at.
    time: u64,
}

impl Staged {
    /// The file the copy holds as `name`.
    fn file(&self, name: &Path) -> Result<&entries::Entry, Refused> {
        self.kept
            .entries
            .iter()
            .find(|entry| entry.name == name && entry.size.is_some())
            .ok_or_else(|| Refused::Here {
                at: name.to_path_buf(),
                why: "the copy holds no such file".to_owned(),
            })
    }

    /// The content of the one file the copy holds as `name`, as it is staged.
    ///
    /// # Errors
    ///
    /// Where the copy holds no such file, and where the engine does not hand it over.
    pub async fn read(&self, engine: &dyn Trees, name: &Path) -> Result<Vec<u8>, Refused> {
        let (name, trees) = (self.file(name)?.name.clone(), self.service.trees());
        let staged = self.service.staged();
        Ok(taking(engine, &self.service.owner, &staged, move |from| {
            entries::content(from, &trees, &name)
        })
        .await?)
    }

    /// Put `bytes` in the one file the copy holds as `name`, before it is switched. It keeps its
    /// owner, group and mode, and no link is followed: a staged copy holds none.
    ///
    /// # Errors
    ///
    /// Where the copy holds no such file, and where the engine does not unpack it.
    pub async fn write(
        &self,
        engine: &dyn Trees,
        name: &Path,
        bytes: Vec<u8>,
    ) -> Result<(), Refused> {
        let (file, trees, time) = (self.file(name)?.clone(), self.service.trees(), self.time);
        engine
            .write(
                &self.service.owner,
                &self.service.staged(),
                Box::new(move |into| returning::replaced(&file, &bytes, &trees, time, into)),
            )
            .await?;
        Ok(())
    }
}

/// Stage what the kept archive `opening` holds of `service` beside what it is to replace, at
/// `time`, and hold it to the archive. A directory the archive holds nothing of is left as it
/// is. What an act cut off before left at these directories is put right first.
///
/// # Errors
///
/// Where the archive is not one of lemonfiber's or cannot be read, where a container may write a
/// mount point of the service, where the engine does not unpack it, and where what it unpacked
/// is not what the archive holds. Nothing of the service
/// is touched then, and what was staged is taken away again.
pub async fn stage(
    engine: &dyn Trees,
    service: &Service,
    opening: &Opening,
    time: u64,
    meter: Arc<dyn Meter>,
) -> Result<Staged, Refused> {
    let (all, opened) = (service.trees(), Arc::clone(opening));
    let kept = away(move || returning::read(&mut *opened()?, &all)).await?;
    let service = service.with(|directory| {
        kept.entries
            .iter()
            .any(|entry| entry.name.starts_with(&directory.tree.kept_as))
    });
    let mut staged = Staged {
        service,
        kept,
        earlier: Vec::new(),
        discarded: Vec::new(),
        time,
    };
    staged.service.unwritten(engine).await?;
    for directory in &staged.service.directories {
        let place = &directory.place;
        let left = Place::found(std::slice::from_ref(place), time)
            .map_err(|error| Refused::here(place.at(), &error))?;
        staged.earlier.extend(left.kept);
        staged.discarded.extend(left.discarded);
    }
    if let Err(refused) = unpacked(engine, &staged, opening, meter).await {
        deleted(engine, &staged.service.owner, staged.service.staged()).await;
        return Err(refused);
    }
    Ok(staged)
}

/// Have the engine unpack what `opening` holds of `staged` where it is staged, and hold what it
/// unpacked to it.
async fn unpacked(
    engine: &dyn Trees,
    staged: &Staged,
    opening: &Opening,
    meter: Arc<dyn Meter>,
) -> Result<(), Refused> {
    let (service, trees) = (&staged.service, staged.service.trees());
    for directory in service.staged() {
        std::fs::create_dir_all(crate::within::directory_of(&directory))
            .and_then(|()| std::fs::create_dir(&directory))
            .map_err(|error| Refused::here(&directory, &error))?;
    }
    let (opened, given) = (Arc::clone(opening), trees.clone());
    engine
        .write(
            &service.owner,
            &service.staged(),
            Box::new(move |into| returning::given(&mut *opened()?, &given, into, meter.as_ref())),
        )
        .await?;
    let whole: Vec<Tree> = trees
        .into_iter()
        .map(|tree| Tree {
            left_out: Vec::new(),
            ..tree
        })
        .collect();
    let back = taking(engine, &service.owner, &service.staged(), move |from| {
        entries::measured(from, &whole)
    })
    .await?;
    match returning::compared(&staged.kept, &back.taken) {
        Some(differs) => Err(Refused::Differs(differs)),
        None => Ok(()),
    }
}

/// Put every one of `staged` in its place, or none: what was replaced can be put back until it
/// is let go.
///
/// # Errors
///
/// Returns [`Unswitched`] where one directory cannot be switched, with the rest as they were, and
/// where a container may write a mount point among them, with nothing moved.
pub async fn switched(engine: &dyn Trees, staged: &[Staged]) -> Result<Switched, Unswitched> {
    for one in staged {
        let unwritten = one.service.unwritten(engine).await;
        unwritten.map_err(|refused| Unswitched {
            at: PathBuf::from(&one.service.owner.service),
            why: std::io::Error::other(refused.to_string()),
            astray: Vec::new(),
        })?;
    }
    switch(
        staged
            .iter()
            .flat_map(|staged| &staged.service.directories)
            .map(|directory| directory.place.clone())
            .collect(),
    )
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
        let within = [Place::of(crate::within::directory_of(&path), None)];
        let is_still = unwritten(engine, &within, |one| owner.runs(one))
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
    let trees = vec![Tree {
        kept_as: PathBuf::from("discarded"),
        left_out: Vec::new(),
    }];
    let (paths, called) = ([path.to_path_buf()], trees.clone());
    let held = taking(engine, owner, &paths, move |from| {
        entries::everything(from, &called)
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

/// `work` on a thread that may block.
async fn away<T: Send + 'static>(
    work: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> Result<T, Unmoved> {
    let done = tokio::task::spawn_blocking(work).await;
    done.map_err(std::io::Error::other)
        .and_then(|done| done)
        .map_err(|error| Unmoved::Here {
            reason: error.to_string(),
        })
}

#[cfg(test)]
mod tests;
