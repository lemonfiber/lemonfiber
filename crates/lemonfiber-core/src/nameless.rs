//! Carrying what a volume nobody named holds into the mount that takes its place.
//!
//! What a volume holds was written by a service, so nothing in it is trusted to say where it
//! goes: only plain files and directories are carried, under the names they have beneath the
//! volume, and the engine unpacks them in a directory made new for them. That directory stands
//! beside the mount, where no service reaches it, and takes the mount's place by one rename
//! once it was read back and is on the disk. The volume is only ever read.

use std::ffi::OsString;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;

use crate::copying::Meter;
use crate::held::entries::{Entry, Measured, Taken, Tree};
use crate::held::passage::{Entrance, UNREAD, passage};
use crate::held::returning::{Differs, compared, given};
use crate::held::switching::Place;
use crate::held::{Directory, Refused, Service, deleted, everything, keep, measured};
use crate::ports::docker::{
    EngineVolumes, Failure, Giving, Owner, Taking, Trees, Unmoved, Writing,
};

/// What a copy on its way into a mount is called, after the mount.
const ARRIVING: &str = ".arriving";

/// What the directory a file with more than one name waits in is called, after the mount.
const WAITING: &str = ".arriving-names";

/// What a copy calls the volume it is made of.
const FILES: &str = "files";

/// Whether the owner a file has beneath a mount is the one the engine gave it: elsewhere the
/// mount is shared with a machine the engine runs in, which has users of its own.
const KEEPS_OWNERS: bool = matches!(crate::platform::HOST_OS, crate::platform::HostOs::Linux);

/// A volume of the engine's, read as a service's directories are.
pub struct Volume<'a> {
    /// The engine that keeps it.
    pub engine: &'a dyn EngineVolumes,
    /// Its name.
    pub name: &'a str,
}

#[async_trait]
impl Trees for Volume<'_> {
    async fn read(&self, owner: &Owner, _: &[PathBuf], taking: Taking) -> Result<(), Unmoved> {
        self.engine.read(owner, self.name, taking).await
    }

    async fn write(&self, _: &Owner, _: &[PathBuf], _: Giving) -> Result<(), Unmoved> {
        Err(Unmoved::Here {
            reason: format!("the volume {} is only read", self.name),
        })
    }

    async fn writing(&self) -> Result<Vec<Writing>, Failure> {
        Ok(Vec::new())
    }

    async fn swept(&self, _: &str) -> Result<(), Failure> {
        Ok(())
    }
}

/// How many files `taken` holds, each name of one counted.
#[must_use]
pub fn files(taken: &Taken) -> usize {
    let entries = taken.entries.iter();
    entries.filter(|entry| entry.size.is_some()).count()
}

/// Each path of `taken` that is no file and no directory, as the volume has it.
#[must_use]
pub fn links(taken: &Taken) -> Vec<PathBuf> {
    let within = |path: &PathBuf| {
        path.strip_prefix(FILES)
            .map_or_else(|_| path.clone(), Path::to_path_buf)
    };
    taken.apart.iter().map(within).collect()
}

/// `owner` with the one directory `at`.
fn service(owner: &Owner, at: &Path) -> Service {
    Service {
        owner: owner.clone(),
        directories: vec![Directory {
            place: Place::new(at.to_path_buf()),
            tree: whole(),
        }],
    }
}

/// All of a volume, as a copy calls it.
fn whole() -> Tree {
    Tree {
        kept_as: PathBuf::from(FILES),
        left_out: Vec::new(),
    }
}

/// `mount` with `what` after its name.
fn beside(mount: &Path, what: &str) -> PathBuf {
    let mut name: OsString = mount.file_name().unwrap_or_default().to_os_string();
    name.push(what);
    mount.with_file_name(name)
}

/// Every path a copy into `mount` makes beside it, which no service may have as its own.
#[must_use]
pub fn made_beside(mount: &Path) -> [PathBuf; 2] {
    [beside(mount, ARRIVING), beside(mount, WAITING)]
}

/// What `volume` of `owner` holds, copying nothing.
///
/// # Errors
///
/// Where the engine does not hand it over, and where something at the top of it has a name
/// lemonfiber gives its own copies, which no copy takes.
pub async fn weighed(volume: &Volume<'_>, owner: &Owner) -> Result<Measured, Unmoved> {
    let holds = everything(volume, &service(owner, Path::new(""))).await?;
    let entries = holds.taken.entries.iter().map(|entry| &entry.name);
    let reserved = entries
        .chain(&holds.taken.apart)
        .filter_map(|name| name.components().nth(1))
        .map(|top| top.as_os_str().to_string_lossy())
        .find(|top| Place::is_ours(top));
    match reserved {
        None => Ok(holds),
        Some(name) => Err(Unmoved::Here {
            reason: format!(
                "it holds {name}, a name lemonfiber gives its own copies, so it would be left out"
            ),
        }),
    }
}

/// Take away what a copy into `mount` that was cut off left beside it. A link there is taken
/// away itself, and what it leads to is left alone.
///
/// # Errors
///
/// Where something still stands there.
pub async fn cleared(engine: &dyn Trees, owner: &Owner, mount: &Path) -> Result<(), Refused> {
    for path in made_beside(mount) {
        let refused = |why: String| Refused::Here {
            at: path.clone(),
            why,
        };
        match std::fs::symlink_metadata(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(refused(error.to_string())),
            Ok(found) if found.is_dir() => {
                let standing = deleted(engine, owner, vec![path.clone()]).await;
                if !standing.is_empty() {
                    return Err(refused("what lies there could not be removed".to_owned()));
                }
            }
            Ok(_) => std::fs::remove_file(&path).map_err(|error| refused(error.to_string()))?,
        }
    }
    Ok(())
}

/// Carry what `volume` of `owner` holds, as it was `weighed`, into `mount`, which holds
/// nothing and whose parent is there: `engine` unpacks it beside the mount, it is read back
/// and flushed to the disk, and then takes the mount's place.
///
/// # Errors
///
/// Where the engine does not hand it over or unpack it, where the volume is not what was
/// weighed any more, where what was unpacked is not what the volume holds, and where the mount
/// holds something by now. Nothing is left beside the mount then, but for what could not be
/// taken away.
pub async fn carried(
    volume: &Volume<'_>,
    engine: &dyn Trees,
    owner: &Owner,
    mount: &Path,
    (weighed, meter): (Arc<Measured>, Arc<dyn Meter>),
) -> Result<(), Refused> {
    cleared(engine, owner, mount).await?;
    let [arriving, waiting] = made_beside(mount);
    let done = async {
        for made in [&arriving, &waiting] {
            lemonfiber_platform::fs::private_directory(made, false)
                .map_err(|error| here(made, &error))?;
        }
        unpacked(
            volume,
            engine,
            owner,
            (&arriving, &waiting),
            (Arc::clone(&weighed), meter),
        )
        .await?;
        let back = measured(engine, &service(owner, &arriving)).await?;
        if let Some(differs) = differing(&weighed.taken, &back.taken, KEEPS_OWNERS) {
            return Err(Refused::Differs(differs));
        }
        lemonfiber_platform::fs::sync_everything();
        put(&arriving, mount)
    }
    .await;
    match (&done, cleared(engine, owner, mount).await) {
        (Ok(()), Err(left)) => Err(left),
        _ => done,
    }
}

/// Whether the directory `at` of `owner` holds exactly what a volume weighed as `holds` does.
///
/// # Errors
///
/// Where the engine does not hand the directory over.
pub async fn is_same(
    engine: &dyn Trees,
    owner: &Owner,
    at: &Path,
    holds: &Measured,
) -> Result<bool, Unmoved> {
    let found = measured(engine, &service(owner, at)).await?;
    Ok(differing(&holds.taken, &found.taken, KEEPS_OWNERS).is_none())
}

/// Have `engine` unpack what `volume` holds in `arriving`, a file with more than one name kept
/// in `waiting` until it was named the last time.
async fn unpacked(
    volume: &Volume<'_>,
    engine: &dyn Trees,
    owner: &Owner,
    (arriving, waiting): (&Path, &Path),
    (weighed, meter): (Arc<Measured>, Arc<dyn Meter>),
) -> Result<(), Refused> {
    let (entrance, mut exit) = passage();
    let giving: Giving = Box::new(move |into| given(&mut exit, &[whole()], into, &Untold));
    let targets = [arriving.to_path_buf()];
    let source = service(owner, Path::new(""));
    let handing = async {
        let into = tar::Builder::new(entrance);
        let spool = waiting.to_path_buf();
        let kept = keep(volume, &source, weighed, spool, into, meter).await?;
        kept.into_inner()
            .and_then(Entrance::done)
            .map_err(|error| gone(&error))
    };
    let (handed, written) = tokio::join!(handing, engine.write(owner, &targets, giving));
    match handed {
        Err(Unmoved::Here { reason }) if reason == UNREAD => {}
        Err(why) => return Err(why.into()),
        Ok(()) => {}
    }
    Ok(written?)
}

/// What an error of the passage is said as.
fn gone(error: &Error) -> Unmoved {
    Unmoved::Here {
        reason: error.to_string(),
    }
}

/// A meter told nothing: what is unpacked was told of as it was read.
pub(crate) struct Untold;

impl Meter for Untold {
    fn whole(&self, _: u64) {}

    fn writing(&self, _: &str) {}

    fn wrote(&self, _: u64) {}
}

/// The first way `found`, read back from a copy, is not what `kept`, read off the volume, was:
/// by name and size, and by owner, group and mode where `keeps_owners`.
fn differing(kept: &Taken, found: &Taken, keeps_owners: bool) -> Option<Differs> {
    let held = |taken: &Taken, apart: Vec<PathBuf>| Taken {
        entries: taken
            .entries
            .iter()
            .map(|entry| held_to(entry, keeps_owners))
            .collect(),
        apart,
    };
    compared(&held(kept, Vec::new()), &held(found, found.apart.clone()))
}

/// What a comparison holds `entry` to.
fn held_to(entry: &Entry, keeps_owners: bool) -> Entry {
    let mut entry = entry.clone();
    if !keeps_owners {
        (entry.user, entry.group, entry.mode) = (0, 0, 0);
    }
    entry
}

/// Put `arriving` where `mount` is, which is nothing or an empty directory.
///
/// # Errors
///
/// Where the mount is anything else, and where the platform does not rename.
fn put(arriving: &Path, mount: &Path) -> Result<(), Refused> {
    match std::fs::remove_dir(mount) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(here(mount, &error)),
        _ => {}
    }
    std::fs::rename(arriving, mount).map_err(|error| here(mount, &error))?;
    let above = crate::within::directory_of(mount);
    lemonfiber_platform::fs::sync_directory(above).map_err(|error| here(above, &error))
}

/// A refusal over `at`, in the words of `error`.
fn here(at: &Path, error: &Error) -> Refused {
    Refused::Here {
        at: at.to_path_buf(),
        why: error.to_string(),
    }
}

#[cfg(test)]
mod tests;
