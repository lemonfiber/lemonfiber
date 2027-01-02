//! The volumes a test says the engine keeps, which container has which, and which of them a run
//! read.

use std::collections::BTreeMap;
use std::io::{Read, Result};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use lemonfiber_ports::docker::{EngineVolumes, Failure, Nameless, Owner, TREES, Taking, Unmoved};
use tar::EntryType;

/// Who owns every file of a volume, and its mode.
const OWNED: (u64, u64, u32) = (911, 1911, 0o640);

/// One thing a volume holds.
#[derive(Debug, Clone)]
enum Held {
    /// A file, with what it holds.
    File(String),
    /// A link, with where it leads.
    Link(String),
    /// Another name of the file kept under this one.
    Again(String),
    /// An empty file under a name written as it is, which no honest archive holds.
    Planted,
}

/// What an engine keeps, and how it answers.
#[derive(Debug, Default)]
struct Kept {
    /// Each volume, with what it holds by its path inside.
    volumes: BTreeMap<String, BTreeMap<String, Held>>,
    /// Each volume nobody named a container has, by the container's id.
    had: BTreeMap<String, Vec<Nameless>>,
    /// Each path an image declares a volume at, by what the image's reference starts with.
    declared: Vec<(String, String)>,
    /// Each volume read, in order.
    read: Vec<String>,
    /// What a volume holds from its next read but one on, once.
    then: Option<(String, String, String)>,
    /// How many more reads it answers, where it stops at some point.
    left: Option<usize>,
    /// Whether it does not say what it keeps.
    is_silent: bool,
}

/// An engine keeping exactly these volumes, recording each one read.
#[derive(Debug, Default)]
pub struct Volumed {
    kept: Mutex<Kept>,
}

impl Volumed {
    /// An engine keeping no volume.
    #[must_use]
    pub fn none() -> Arc<Self> {
        Self::holding(&[])
    }

    /// An engine keeping each named volume, holding these files.
    #[must_use]
    pub fn holding(held: &[(&str, &[(&str, &str)])]) -> Arc<Self> {
        let volumed = Self::default();
        volumed.with(|kept| {
            for (volume, files) in held {
                let files = files
                    .iter()
                    .map(|(name, text)| ((*name).to_owned(), Held::File((*text).to_owned())));
                kept.volumes.insert((*volume).to_owned(), files.collect());
            }
        });
        Arc::new(volumed)
    }

    /// An engine that cannot be reached to say what it keeps.
    #[must_use]
    pub fn silent() -> Arc<Self> {
        let volumed = Self::default();
        volumed.with(|kept| kept.is_silent = true);
        Arc::new(volumed)
    }

    /// The name the engine gives the volume nobody named that `number` stands for.
    #[must_use]
    pub fn given(number: u8) -> String {
        format!("{number:02x}").repeat(32)
    }

    /// The container `id` has the volume `volume` at `at`.
    pub fn had(&self, id: &str, volume: &str, at: &str) {
        self.with(|kept| {
            kept.had.entry(id.to_owned()).or_default().push(Nameless {
                volume: volume.to_owned(),
                at: at.into(),
            });
        });
    }

    /// Every image whose reference starts with `image` declares a volume at `at`.
    pub fn declares(&self, image: &str, at: &str) {
        self.with(|kept| kept.declared.push((image.to_owned(), at.to_owned())));
    }

    /// The container `id` has `volume`, which holds nothing, at `at` in place of another.
    pub fn replaced(&self, id: &str, at: &str, volume: &str) {
        self.with(|kept| {
            let had = kept.had.entry(id.to_owned()).or_default();
            had.retain(|one| one.at != std::path::Path::new(at));
            kept.volumes.entry(volume.to_owned()).or_default();
        });
        self.had(id, volume, at);
    }

    /// The volume `volume` holds the file `name` with `text` from now on.
    pub fn wrote(&self, volume: &str, name: &str, text: &str) {
        self.put(volume, name, Held::File(text.to_owned()));
    }

    /// The volume `volume` holds a link called `name` to `target`.
    pub fn link(&self, volume: &str, name: &str, target: &str) {
        self.put(volume, name, Held::Link(target.to_owned()));
    }

    /// The volume `volume` is handed over with an empty file called `name`, whatever that is.
    pub fn planted(&self, volume: &str, name: &str) {
        self.put(volume, name, Held::Planted);
    }

    /// The volume `volume` holds the file it keeps as `first` under `name` as well.
    pub fn again(&self, volume: &str, name: &str, first: &str) {
        self.put(volume, name, Held::Again(first.to_owned()));
    }

    /// Once the volume `volume` was read, its file `name` holds `text`.
    pub fn changing(&self, volume: &str, name: &str, text: &str) {
        let then = (volume.to_owned(), name.to_owned(), text.to_owned());
        self.with(|kept| kept.then = Some(then));
    }

    /// Hand a volume over `times` more, and refuse after that.
    pub fn stopping_after(&self, times: usize) {
        self.with(|kept| kept.left = Some(times));
    }

    /// The volume `volume` is gone.
    pub fn lost(&self, volume: &str) {
        self.with(|kept| kept.volumes.remove(volume));
    }

    /// Every volume read, in order.
    #[must_use]
    pub fn handed_over(&self) -> Vec<String> {
        self.with(|kept| kept.read.clone())
    }

    /// Put `held` in the volume `volume` as `name`.
    fn put(&self, volume: &str, name: &str, held: Held) {
        self.with(|kept| {
            let holds = kept.volumes.entry(volume.to_owned()).or_default();
            holds.insert(name.to_owned(), held);
        });
    }

    /// `asked` of what is kept.
    fn with<T>(&self, asked: impl FnOnce(&mut Kept) -> T) -> T {
        asked(&mut self.kept.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// `asked` of what is kept, unless this engine cannot be reached.
    fn answering<T>(&self, asked: impl FnOnce(&mut Kept) -> T) -> std::result::Result<T, Failure> {
        self.with(|kept| {
            if kept.is_silent {
                return Err(unanswered());
            }
            Ok(asked(kept))
        })
    }

    /// The archive of the volume `name`, as the engine makes it.
    fn archive(&self, name: &str) -> std::result::Result<Vec<u8>, Unmoved> {
        let held = self.answering(|kept| {
            if kept.left == Some(0) {
                return Err(Unmoved::Engine(unanswered()));
            }
            kept.left = kept.left.map(|left| left - 1);
            let held = kept.volumes.get(name).cloned();
            let held = held.ok_or_else(|| here(format!("the engine keeps no volume {name}")))?;
            kept.read.push(name.to_owned());
            if let Some((volume, file, text)) = kept.then.take() {
                let holds = kept.volumes.entry(volume).or_default();
                holds.insert(file, Held::File(text));
            }
            Ok(held)
        })??;
        packed(&held).map_err(here)
    }
}

#[async_trait]
impl EngineVolumes for Volumed {
    async fn kept(&self, name: &str) -> std::result::Result<bool, Failure> {
        self.answering(|kept| kept.volumes.contains_key(name))
    }

    async fn nameless(&self, id: &str) -> std::result::Result<Vec<Nameless>, Failure> {
        self.answering(|kept| kept.had.get(id).cloned().unwrap_or_default())
    }

    async fn declared(
        &self,
        reference: &str,
    ) -> std::result::Result<Vec<std::path::PathBuf>, Failure> {
        self.answering(|kept| {
            let of = |image: &String| reference.starts_with(image.as_str());
            let declared = kept.declared.iter().filter(|(image, _)| of(image));
            declared.map(|(_, at)| at.into()).collect()
        })
    }

    async fn adrift(&self) -> std::result::Result<Vec<String>, Failure> {
        self.answering(|kept| {
            let had: Vec<&String> = kept.had.values().flatten().map(|one| &one.volume).collect();
            kept.volumes
                .keys()
                .filter(|name| Nameless::is_given(name) && !had.contains(name))
                .cloned()
                .collect()
        })
    }

    async fn read(
        &self,
        _owner: &Owner,
        name: &str,
        taking: Taking,
    ) -> std::result::Result<(), Unmoved> {
        let archive = self.archive(name)?;
        let mut reading: &mut dyn Read = &mut &*archive;
        taking(&mut reading).map_err(here)
    }
}

/// The archive of a volume holding `held`, each directory before what is in it.
fn packed(held: &BTreeMap<String, Held>) -> Result<Vec<u8>> {
    let mut archive = tar::Builder::new(Vec::new());
    let root = Path::new(TREES).join("0");
    let mut made = Vec::new();
    directory(&mut archive, &root)?;
    let (again, first): (Vec<_>, Vec<_>) = held
        .iter()
        .partition(|(_, held)| matches!(held, Held::Again(_)));
    for (name, held) in first.into_iter().chain(again) {
        if matches!(held, Held::Planted) {
            let mut header = header(EntryType::Regular);
            let raw = format!("{TREES}/0/{name}");
            for (to, from) in header.as_old_mut().name.iter_mut().zip(raw.bytes()) {
                *to = from;
            }
            header.set_cksum();
            archive.append(&header, std::io::empty())?;
            continue;
        }
        let at = root.join(name);
        let mut above: Vec<&Path> = at
            .ancestors()
            .skip(1)
            .take_while(|above| *above != root)
            .collect();
        above.reverse();
        for one in above {
            if !made.contains(&one.to_path_buf()) {
                directory(&mut archive, one)?;
                made.push(one.to_path_buf());
            }
        }
        let mut header = header(EntryType::Regular);
        match held {
            Held::File(text) => {
                header.set_size(text.len() as u64);
                archive.append_data(&mut header, &at, text.as_bytes())?;
            }
            Held::Link(target) => {
                header.set_entry_type(EntryType::Symlink);
                archive.append_link(&mut header, &at, target)?;
            }
            Held::Again(first) => {
                header.set_entry_type(EntryType::Link);
                archive.append_link(&mut header, &at, root.join(first))?;
            }
            Held::Planted => {}
        }
    }
    archive.into_inner()
}

/// Put the directory `at` in `archive`.
fn directory(archive: &mut tar::Builder<Vec<u8>>, at: &Path) -> Result<()> {
    let mut header = header(EntryType::Directory);
    header.set_mode(0o755);
    archive.append_data(&mut header, at, std::io::empty())
}

/// The header of an entry of the kind `kind`.
fn header(kind: EntryType) -> tar::Header {
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(kind);
    header.set_uid(OWNED.0);
    header.set_gid(OWNED.1);
    header.set_mode(OWNED.2);
    header.set_mtime(1);
    header.set_size(0);
    header
}

/// What an engine that cannot be reached answers.
fn unanswered() -> Failure {
    Failure::Unreachable {
        reason: "the engine did not answer".to_owned(),
    }
}

/// What went wrong on this machine, as the engine's client says it.
fn here(error: impl std::fmt::Display) -> Unmoved {
    Unmoved::Here {
        reason: error.to_string(),
    }
}
