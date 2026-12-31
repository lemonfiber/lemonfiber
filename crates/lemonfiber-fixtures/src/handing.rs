//! An engine that hands over a service's own directories and unpacks them again, on a real
//! disk, remembering who owns each file: a test cannot give one away, and an engine can.

use std::collections::BTreeMap;
use std::io::{Read, Result, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use lemonfiber_platform::fs::{numbered, owned, set_mode_at};
use lemonfiber_ports::docker::{Failure, Giving, Owner, Taking, Trees, Unmoved, Writing, TREES};
use tar::EntryType;

/// The owner, the group and the mode of a file, by number.
pub type Owned = (u64, u64, u32);

/// Who owns what nobody gave to anybody, which has the mode it has on the disk.
const NOBODYS: (u64, u64) = (1000, 1000);

/// The fake.
#[derive(Debug, Default)]
pub struct Handing {
    owners: Mutex<BTreeMap<u64, Owned>>,
    /// The services whose directories were reached, each with whether they were written.
    asked: Mutex<Vec<(String, bool)>>,
    /// Each container that is not stopped.
    writing: Mutex<Vec<Writing>>,
    /// How many more times it answers, where it stops at some point.
    left: Mutex<Option<usize>>,
    /// The user it makes the owner of all it unpacks, where it is not the one it is given.
    mapped: Option<u64>,
    /// Whether it says it handed everything over and handed nothing.
    is_silent: bool,
    /// Whether it refuses to unpack anything.
    is_full: bool,
}

impl Handing {
    /// One that does what it is asked.
    #[must_use]
    pub fn willing() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// One that makes `user` the owner of everything it unpacks.
    #[must_use]
    pub fn mapping_all_to(user: u64) -> Arc<Self> {
        Arc::new(Self {
            mapped: Some(user),
            ..Self::default()
        })
    }

    /// One that says it handed everything over and handed nothing.
    #[must_use]
    pub fn silent() -> Arc<Self> {
        Arc::new(Self {
            is_silent: true,
            ..Self::default()
        })
    }

    /// One that hands over what it is asked for and refuses to unpack anything.
    #[must_use]
    pub fn unpacking_nothing() -> Arc<Self> {
        Arc::new(Self {
            is_full: true,
            ..Self::default()
        })
    }

    /// Answer `times` more, and refuse after that.
    pub fn stopping_after(&self, times: usize) {
        if let Ok(mut left) = self.left.lock() {
            *left = Some(times);
        }
    }

    /// Have these containers, and no others, run from now on.
    pub fn run(&self, writing: Vec<Writing>) {
        *self.writing.lock().unwrap_or_else(PoisonError::into_inner) = writing;
    }

    /// Give the file or directory at `path` to `owned`.
    pub fn give(&self, path: &Path, owned: Owned) {
        let _ = number(path)
            .zip(self.owners.lock().ok())
            .map(|(file, mut owners)| owners.insert(file, owned));
    }

    /// Who owns the file or directory at `path`.
    #[must_use]
    pub fn owner(&self, path: &Path) -> Owned {
        number(path)
            .zip(self.owners.lock().ok())
            .and_then(|(file, owners)| owners.get(&file).copied())
            .unwrap_or_else(|| (NOBODYS.0, NOBODYS.1, mode(path)))
    }

    /// Each service whose directories were reached, and whether they were written.
    #[must_use]
    pub fn asked(&self) -> Vec<(String, bool)> {
        self.asked
            .lock()
            .map(|asked| asked.clone())
            .unwrap_or_default()
    }

    /// Note that `owner` was asked for, and refuse where this has answered enough.
    fn answers(&self, owner: &Owner, writes: bool) -> std::result::Result<(), Failure> {
        if let Ok(mut asked) = self.asked.lock() {
            asked.push((owner.service.clone(), writes));
        }
        if writes && self.is_full {
            return Err(Failure::Unreachable {
                reason: "the disk is full".to_owned(),
            });
        }
        let mut left = self.left.lock().unwrap_or_else(PoisonError::into_inner);
        if *left == Some(0) {
            return Err(Failure::Unreachable {
                reason: "it stopped answering".to_owned(),
            });
        }
        *left = left.map(|times| times - 1);
        drop(left);
        Ok(())
    }

    /// Each container that may write, or that the engine stopped answering.
    fn still_writing(&self) -> std::result::Result<Vec<Writing>, Failure> {
        let left = *self.left.lock().unwrap_or_else(PoisonError::into_inner);
        if left == Some(0) {
            return Err(Failure::Unreachable {
                reason: "it stopped answering".to_owned(),
            });
        }
        let writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(writing.clone())
    }

    /// Everything at and beneath `from`, called `name` in `archive`, a file already in it by the
    /// name `firsts` has it under.
    fn packed(
        &self,
        (archive, firsts): (&mut tar::Builder<Vec<u8>>, &mut BTreeMap<u64, PathBuf>),
        name: &Path,
        from: &Path,
    ) -> Result<()> {
        let meta = std::fs::symlink_metadata(from)?;
        let (user, group, mode) = self.owner(from);
        let mut header = tar::Header::new_gnu();
        header.set_uid(user);
        header.set_gid(group);
        header.set_mode(mode);
        header.set_mtime(1);
        header.set_size(0);
        if meta.is_symlink() {
            header.set_entry_type(EntryType::Symlink);
            return archive.append_link(&mut header, name, std::fs::read_link(from)?);
        }
        if meta.is_file() {
            let first = number(from).map(|file| firsts.entry(file).or_insert_with(|| name.into()));
            if let Some(first) = first.filter(|first| first.as_path() != name) {
                header.set_entry_type(EntryType::Link);
                return archive.append_link(&mut header, name, first);
            }
            header.set_entry_type(EntryType::Regular);
            header.set_size(meta.len());
            return archive.append_data(&mut header, name, std::fs::File::open(from)?);
        }
        header.set_entry_type(EntryType::Directory);
        archive.append_data(&mut header, name, std::io::empty())?;
        let mut within = std::fs::read_dir(from)?.collect::<Result<Vec<_>>>()?;
        within.sort_by_key(std::fs::DirEntry::file_name);
        for entry in within {
            let name = name.join(entry.file_name());
            self.packed((&mut *archive, &mut *firsts), &name, &entry.path())?;
        }
        Ok(())
    }

    /// Hand `taking` what `trees` hold, as `owner`.
    fn read_out(
        &self,
        owner: &Owner,
        trees: &[PathBuf],
        taking: Taking,
    ) -> std::result::Result<(), Unmoved> {
        self.answers(owner, false)?;
        if self.is_silent {
            return Ok(());
        }
        let (mut archive, mut firsts) = (tar::Builder::new(Vec::new()), BTreeMap::new());
        for (place, tree) in trees.iter().enumerate() {
            let name = Path::new(TREES).join(place.to_string());
            self.packed((&mut archive, &mut firsts), &name, tree)
                .map_err(here)?;
        }
        let archive = archive.into_inner().map_err(here)?;
        let mut reading: &mut dyn Read = &mut &*archive;
        taking(&mut reading).map_err(here)
    }

    /// Unpack what `giving` writes over `trees`, as `owner`.
    fn written_in(
        &self,
        owner: &Owner,
        trees: &[PathBuf],
        giving: Giving,
    ) -> std::result::Result<(), Unmoved> {
        self.answers(owner, true)?;
        let mut archive = Vec::new();
        let mut writing: &mut dyn Write = &mut archive;
        giving(&mut writing).map_err(here)?;
        self.unpacked(&archive, trees).map_err(here)
    }

    /// Unpack `archive` over `trees`.
    fn unpacked(&self, archive: &[u8], trees: &[PathBuf]) -> Result<()> {
        for entry in tar::Archive::new(archive).entries()? {
            let mut entry = entry?;
            let name = entry.path()?.into_owned();
            let mut parts = name.components().skip(1);
            let tree = parts
                .next()
                .and_then(|place| place.as_os_str().to_str()?.parse::<usize>().ok())
                .and_then(|place| trees.get(place));
            let at = tree.map(|tree| {
                parts
                    .filter(|part| matches!(part, Component::Normal(_)))
                    .fold(tree.clone(), |at, part| at.join(part))
            });
            at.map_or(Ok(()), |at| self.put(&mut entry, &at))?;
        }
        Ok(())
    }

    /// Unpack `entry` at `at`, with the mode and the owner it names.
    fn put(&self, entry: &mut tar::Entry<'_, &[u8]>, at: &Path) -> Result<()> {
        let header = entry.header().clone();
        if header.entry_type() == EntryType::Directory {
            std::fs::create_dir_all(at)?;
        } else {
            std::io::copy(entry, &mut std::fs::File::create(at)?)?;
        }
        set_mode_at(at, header.mode()? & 0o777)?;
        let user = self.mapped.unwrap_or(header.uid()?);
        self.give(at, (user, header.gid()?, header.mode()?));
        Ok(())
    }
}

/// The number the platform gives the file at `path`.
fn number(path: &Path) -> Option<u64> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    Some(numbered(path, &meta).file)
}

/// The mode the platform gives the file at `path`, or an everyday one where it gives none.
fn mode(path: &Path) -> u32 {
    std::fs::symlink_metadata(path)
        .ok()
        .and_then(|meta| owned(&meta))
        .map_or(0o755, |owned| owned.mode & 0o7777)
}

/// What went wrong on this machine, as the engine's client says it.
fn here(error: impl std::fmt::Display) -> Unmoved {
    Unmoved::Here {
        reason: error.to_string(),
    }
}

#[async_trait]
impl Trees for Handing {
    async fn read(
        &self,
        owner: &Owner,
        trees: &[PathBuf],
        taking: Taking,
    ) -> std::result::Result<(), Unmoved> {
        self.read_out(owner, trees, taking)
    }

    async fn write(
        &self,
        owner: &Owner,
        trees: &[PathBuf],
        giving: Giving,
    ) -> std::result::Result<(), Unmoved> {
        self.written_in(owner, trees, giving)
    }

    async fn writing(&self) -> std::result::Result<Vec<Writing>, Failure> {
        self.still_writing()
    }

    async fn swept(&self, _project: &str) -> std::result::Result<(), Failure> {
        Ok(())
    }
}
