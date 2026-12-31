//! Putting staged copies in the place of the directories they replace, and finding what an
//! act that was cut off left of that.
//!
//! Renames and nothing else: each works on a directory whoever owns what is in it, since the
//! directory above it is the operator's. A directory that is a mount point cannot be renamed,
//! and one that keeps what a copy does not hold must stay, so the entries of either are moved
//! one by one within it, from a record written before the first and kept where no service can
//! write.

use std::ffi::{OsStr, OsString};
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

mod before;
mod record;
mod spelling;

pub use before::{returned, Before};
use record::Record;
use spelling::folded;

/// What the copy that is to go into a place is called, beside it or in it.
const RESTORING: &str = "restoring";

/// What the files a switch took out of a place are called.
const REPLACED: &str = "replaced";

/// What a copy an act has no more use for is called, before the moment it was let go.
const DISCARDED: &str = "discarded";

/// What an interrupted act left and nobody may delete is called, before the moment it was
/// found.
const KEPT: &str = "kept";

/// The record of a switch inside a directory of lemonfiber's own.
const RECORD: &str = ".switching";

/// What a record is called while it is written.
const WRITING: &str = ".switching.writing";

/// Whether `what` is what a switch adds to the name of a directory, a moment included.
fn is_given(what: &str) -> bool {
    [RESTORING, REPLACED].contains(&what)
        || what.split_once('-').is_some_and(|(what, time)| {
            [DISCARDED, KEPT].contains(&what)
                && time.starts_with(|first: char| first.is_ascii_digit())
        })
}

/// One directory a copy goes back to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    at: PathBuf,
    how: How,
}

/// How a copy takes the place of what is at a directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum How {
    /// The directory itself is renamed.
    Renamed,
    /// Every entry of it is, the directory being a mount point, as the file named here
    /// records. Without one it can be copied and not switched.
    Emptied(Option<PathBuf>),
    /// Each entry the copy has one of is, and any other stays. The directory is lemonfiber's
    /// own and holds the record.
    Merged,
}

impl Place {
    /// Whether `name` is one a switch gives beside or in a directory it puts back, and so
    /// nothing a service or an operator keeps there.
    #[must_use]
    pub fn is_ours(name: &str) -> bool {
        Self::is_reserved(OsStr::new(name))
            || folded(name)
                .rsplit_once('.')
                .is_some_and(|(_, what)| is_given(what))
    }

    /// Whether `name` is one a switch gives in a directory whose entries it moves: no copy holds
    /// an entry of that name at its top. A name a file system may take for one of them is one.
    #[must_use]
    pub fn is_reserved(name: &OsStr) -> bool {
        let name = folded(&name.to_string_lossy());
        name == RECORD || name == WRITING || name.strip_prefix('.').is_some_and(is_given)
    }

    /// Put right what an act cut off at any point left at each of `places`: what it had only
    /// staged is let go, what it had replaced goes back where its place is empty or a record says
    /// how, and is kept otherwise. `time` names what is set aside.
    ///
    /// # Errors
    ///
    /// What the platform said where one of them cannot be read or renamed, and where something
    /// that is no directory lies where only a switch puts one.
    pub fn found(places: &[Self], time: u64) -> Result<Found> {
        let mut found = Found::default();
        for place in places {
            let replaced = place.named(REPLACED);
            if let Some(record) = place.recorded()? {
                place.unwound(&record)?;
            } else if place.stands(&replaced)? {
                if !there(&place.at) {
                    std::fs::rename(&replaced, &place.at)?;
                } else if !place.is_within() || std::fs::remove_dir(&replaced).is_err() {
                    let kept = place.aside(KEPT, time);
                    std::fs::rename(&replaced, &kept)?;
                    found.kept.push(kept);
                }
            }
            dropped(place, time)?;
            found.discarded.extend(place.every(DISCARDED)?);
        }
        Ok(found)
    }

    /// The directory `at`, which is no mount point.
    #[must_use]
    pub const fn new(at: PathBuf) -> Self {
        Self {
            at,
            how: How::Renamed,
        }
    }

    /// The mount point `at`, a switch of which is recorded in the file `record`, one no service
    /// can write.
    #[must_use]
    pub const fn mounted(at: PathBuf, record: Option<PathBuf>) -> Self {
        Self {
            at,
            how: How::Emptied(record),
        }
    }

    /// The directory `at` of lemonfiber's own, whose entries are replaced where the copy has one
    /// of that name and stay where it has none.
    #[must_use]
    pub const fn merged(at: PathBuf) -> Self {
        Self {
            at,
            how: How::Merged,
        }
    }

    /// The directory at `path`, or the one it leads to where it is a link: that one is put
    /// aside and never the link. A switch of a mount point is recorded in the file `record`.
    #[must_use]
    pub fn of(path: &Path, record: Option<PathBuf>) -> Self {
        let linked = std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink());
        let at = if linked {
            path.canonicalize()
        } else {
            std::path::absolute(path)
        };
        let at = at.unwrap_or_else(|_| path.to_path_buf());
        if lemonfiber_platform::fs::is_mount_point(&at) {
            Self::mounted(at, record)
        } else {
            Self::new(at)
        }
    }

    /// Whether the copy is staged in the directory and its entries are switched one by one.
    fn is_within(&self) -> bool {
        self.how != How::Renamed
    }

    /// Whether the directory is a mount point.
    #[must_use]
    pub const fn is_mounted(&self) -> bool {
        matches!(self.how, How::Emptied(_))
    }

    /// The file a switch within the directory is recorded in, where it has one.
    fn record(&self) -> Option<PathBuf> {
        match &self.how {
            How::Renamed => None,
            How::Emptied(record) => record.clone(),
            How::Merged => Some(self.at.join(RECORD)),
        }
    }

    /// Whether anything lies at `path`, one of this place's own.
    ///
    /// # Errors
    ///
    /// Where it lies inside the directory and is no directory itself, a link included: a switch
    /// made none, and nothing is moved through it.
    fn stands(&self, path: &Path) -> Result<bool> {
        match std::fs::symlink_metadata(path) {
            Ok(meta) if self.is_within() && !meta.is_dir() => Err(Error::new(
                ErrorKind::InvalidData,
                format!("{} is no directory lemonfiber made", path.display()),
            )),
            found => Ok(found.is_ok()),
        }
    }

    /// The directory itself.
    #[must_use]
    pub fn at(&self) -> &Path {
        &self.at
    }

    /// Where its copy is staged.
    #[must_use]
    pub fn staged(&self) -> PathBuf {
        self.named(RESTORING)
    }

    /// Where what is there is put aside until a switch is settled.
    #[must_use]
    pub fn replaced(&self) -> PathBuf {
        self.named(REPLACED)
    }

    /// The path of `what` belongs to this place, inside the directory where its entries are
    /// switched and beside it otherwise.
    fn named(&self, what: &str) -> PathBuf {
        if self.is_within() {
            return self.at.join(format!(".{what}"));
        }
        let mut name = self.at.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".{what}"));
        self.at.with_file_name(name)
    }

    /// A path nothing lies at yet, for `what` was set aside at `time`.
    fn aside(&self, what: &str, time: u64) -> PathBuf {
        let first = self.named(&format!("{what}-{time}"));
        (2..=u32::MAX)
            .map(|again| self.named(&format!("{what}-{time}-{again}")))
            .find(|path| !there(path))
            .filter(|_| there(&first))
            .unwrap_or(first)
    }

    /// Every path of `what` set aside at any time: none where the directory they would lie in is
    /// not there.
    fn every(&self, what: &str) -> Result<Vec<PathBuf>> {
        let stem = self.named(&format!("{what}-"));
        let among = crate::within::directory_of(&stem);
        let stem = stem.file_name().unwrap_or_default().to_string_lossy();
        let among_them = match names(among) {
            Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
            read => read?,
        };
        let mut found: Vec<PathBuf> = among_them
            .into_iter()
            .filter(|name| {
                let name = name.to_string_lossy();
                name.starts_with(stem.as_ref()) && Self::is_ours(&name)
            })
            .map(|name| among.join(name))
            .filter(|path| self.stands(path).is_ok())
            .collect();
        found.sort();
        Ok(found)
    }

    /// Every copy an interrupted act left here that is not lemonfiber's to delete.
    ///
    /// # Errors
    ///
    /// What the platform said where the directory they lie in cannot be read.
    pub fn kept(&self) -> Result<Vec<PathBuf>> {
        self.every(KEPT)
    }

    /// The entries of this directory that are not a switch's own.
    fn entries(&self) -> Result<Vec<OsString>> {
        Ok(names(&self.at)?
            .into_iter()
            .filter(|name| !Self::is_reserved(name))
            .collect())
    }

    /// Every rename that puts the staged copy here, in order.
    fn renames(&self) -> Result<Vec<Rename>> {
        let (staged, replaced) = (self.staged(), self.named(REPLACED));
        if !self.is_within() {
            let out = there(&self.at).then(|| Rename(self.at.clone(), replaced));
            return Ok(out
                .into_iter()
                .chain([Rename(staged, self.at.clone())])
                .collect());
        }
        self.stands(&staged)?;
        let (mut before, after) = (self.entries()?, names(&staged)?);
        if let Some(own) = after.iter().find(|name| Self::is_reserved(name)) {
            let at = staged.join(own);
            let why = format!("{} has a name only a switch gives", at.display());
            return Err(Error::new(ErrorKind::InvalidData, why));
        }
        if self.how == How::Merged {
            before.retain(|name| after.contains(name));
        }
        let renames = before
            .iter()
            .map(|name| Rename(self.at.join(name), replaced.join(name)))
            .chain(
                after
                    .iter()
                    .map(|name| Rename(staged.join(name), self.at.join(name))),
            )
            .collect();
        let file = self.record().ok_or_else(|| {
            Error::other("lemonfiber has no directory of its own to record the switch in")
        })?;
        std::fs::create_dir(&replaced)?;
        let _ = lemonfiber_platform::fs::sync_directory(&self.at);
        record::keep(&file, &self.at, Record { before, after })?;
        Ok(renames)
    }

    /// Put every entry a switch cut off inside this directory moved back where it was.
    ///
    /// # Errors
    ///
    /// Where what it took out is not there, such as on a disk that is not mounted: the record
    /// stays then.
    fn unwound(&self, record: &Record) -> Result<()> {
        let (staged, replaced) = (self.staged(), self.named(REPLACED));
        self.stands(&staged)?;
        if !self.stands(&replaced)? {
            return Err(Error::new(
                ErrorKind::NotFound,
                format!(
                    "{}, which a restore put aside, is not there",
                    replaced.display()
                ),
            ));
        }
        for name in &record.after {
            let new = !record.before.contains(name) || there(&replaced.join(name));
            if new && there(&self.at.join(name)) {
                std::fs::rename(self.at.join(name), staged.join(name))?;
            }
        }
        for name in &record.before {
            if there(&replaced.join(name)) {
                std::fs::rename(replaced.join(name), self.at.join(name))?;
            }
        }
        self.closed()
    }

    /// Take away what a switch inside this directory needed, once nothing is in it.
    fn closed(&self) -> Result<()> {
        self.ended()?;
        gone(std::fs::remove_dir(self.named(REPLACED)))
    }

    /// Take away the record of a switch inside this directory, after which nothing puts it back.
    ///
    /// # Errors
    ///
    /// What the platform said where it could not be.
    pub fn ended(&self) -> Result<()> {
        self.record()
            .map_or(Ok(()), |file| record::end(&file, &self.at))
    }

    /// The record of a switch cut off inside this place, where there is one.
    fn recorded(&self) -> Result<Option<Record>> {
        self.record()
            .map_or(Ok(None), |file| record::of(&file, &self.at))
    }
}

/// One rename, from and to.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Rename(PathBuf, PathBuf);

/// What an act that was cut off had left, once it was put right.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// What it had replaced where nobody can say whether it was done: no act deletes it.
    pub kept: Vec<PathBuf>,
    /// What nothing needs any more.
    pub discarded: Vec<PathBuf>,
}

/// Rename the staged copy of `place` as one nothing needs, where there is one.
fn dropped(place: &Place, time: u64) -> Result<()> {
    let staged = place.staged();
    if place.stands(&staged)? {
        std::fs::rename(&staged, place.aside(DISCARDED, time))?;
    }
    Ok(())
}

/// Why a switch was not made.
#[derive(Debug)]
pub struct Unswitched {
    /// The directory that could not be switched.
    pub at: PathBuf,
    /// What the platform said about it.
    pub why: Error,
    /// Each entry that could not be put back afterwards, as where it lies and where it
    /// belongs. Empty where everything is as it was.
    pub astray: Vec<(PathBuf, PathBuf)>,
}

impl std::fmt::Display for Unswitched {
    fn fmt(&self, into: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(into, "{}: {}", self.at.display(), self.why)
    }
}

/// Every place of an act, switched.
#[derive(Debug)]
pub struct Switched {
    places: Vec<Place>,
    done: Vec<Rename>,
}

/// Put the staged copy of each of `places` in its place, or of none.
///
/// # Errors
///
/// Returns [`Unswitched`] where one of them cannot be switched, with those already switched
/// put back.
pub fn switch(places: Vec<Place>) -> std::result::Result<Switched, Unswitched> {
    let mut switched = Switched {
        places: Vec::new(),
        done: Vec::new(),
    };
    for place in places {
        let at = place.at.clone();
        let renames = place.renames();
        switched.places.push(place);
        if let Err(why) = renames.and_then(|renames| switched.moved(renames)) {
            let astray = switched.back();
            return Err(Unswitched { at, why, astray });
        }
    }
    Ok(switched)
}

impl Switched {
    /// Make each of `renames`, noting each once it is made. None takes the place of anything.
    fn moved(&mut self, renames: Vec<Rename>) -> Result<()> {
        for rename in renames {
            if there(&rename.1) {
                let why = format!("something lies at {} already", rename.1.display());
                return Err(Error::new(ErrorKind::AlreadyExists, why));
            }
            std::fs::rename(&rename.0, &rename.1)?;
            self.done.push(rename);
        }
        Ok(())
    }

    /// Put everything back as it was before the switch, the last first. Each entry that would
    /// not go is answered, as where it lies and where it belongs.
    #[must_use]
    pub fn back(self) -> Vec<(PathBuf, PathBuf)> {
        let astray: Vec<(PathBuf, PathBuf)> = self
            .done
            .into_iter()
            .rev()
            .filter(|Rename(from, to)| std::fs::rename(to, from).is_err())
            .map(|Rename(from, to)| (to, from))
            .collect();
        if astray.is_empty() {
            for place in self.places.iter().filter(|place| place.is_within()) {
                let _ = place.closed();
            }
        }
        astray
    }

    /// Let go of what was replaced, once every act on the new files has held: each is renamed
    /// as one nothing needs, and answered for deletion.
    ///
    /// # Errors
    ///
    /// What the platform said where one cannot be renamed. The new files stay either way.
    pub fn settle(self, time: u64) -> Result<Vec<PathBuf>> {
        settled(&self.places, time)
    }
}

/// Let go of what a switch of all of `places` replaced, one that was cut off since included.
///
/// # Errors
///
/// What the platform said where one cannot be renamed. The new files stay either way.
pub fn settled(places: &[Place], time: u64) -> Result<Vec<PathBuf>> {
    let mut let_go = Vec::new();
    for place in places {
        if place.is_within() {
            place.ended()?;
            gone(std::fs::remove_dir(place.staged()))?;
        }
        let replaced = place.named(REPLACED);
        if place.stands(&replaced)? {
            let discarded = place.aside(DISCARDED, time);
            std::fs::rename(&replaced, &discarded)?;
            let_go.push(discarded);
        }
    }
    Ok(let_go)
}

/// Whether anything lies at `path`, a link that leads nowhere included.
fn there(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// The name of each entry of the directory at `path`, in order.
fn names(path: &Path) -> Result<Vec<OsString>> {
    let mut names = std::fs::read_dir(path)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<Result<Vec<_>>>()?;
    names.sort();
    Ok(names)
}

/// A removal, where what was to go not being there is as good.
fn gone(removed: Result<()>) -> Result<()> {
    match removed {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

#[cfg(test)]
mod tests;
