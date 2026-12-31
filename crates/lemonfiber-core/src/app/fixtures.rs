//! Stand-in adapters the app layer's own tests are written against.
//!
//! One fake per port, shared by every module that drives it. Two fakes for one port drift
//! apart — they answer the same call differently, and a test then proves something about
//! its own stand-in rather than about the code under it.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lemonfiber_fixtures::ports::STAMPED;

use crate::archive::{Archive, Archiving, Beside, Fault, Found, Reader, Space};
use crate::backup::{self, Area, Existing, Grounds, Item, Manifest, Scope, SCHEMA};
use crate::config::paths::Paths;
use crate::held::switching::Place;
use crate::held::Opening;
use crate::instant::Instant;
use crate::test_support::a_context;

mod carried;

/// More room than any writer asks to keep free, so a test that is not about room does not
/// have to know what the writer it drives keeps in reserve.
const ROOMY: u64 = 512 * 1024 * 1024;

/// The layout every test about an archive is written against.
///
/// One layout rather than one per module: what a capture writes and what a restore
/// puts back are the same directories, and two spellings of them would let a test
/// pass while proving something about a tree the other half never touches.
pub(crate) fn paths() -> Paths {
    Paths::rooted(Path::new("/cfg"), Path::new("/data"))
}

/// An archive that answers each operation from what the test scripted, and records what it
/// was asked to write, remove and unpack.
///
/// Both halves of the port, because a run holds one adapter that does both: a capture
/// writes archives and a restore reads them, and a fake per half would be two stand-ins
/// that could answer the same question differently.
pub(crate) struct FakeArchive {
    pub(crate) space: Result<Space, Fault>,
    /// Each source that is not there.
    pub(crate) absent: Vec<PathBuf>,
    /// Each source that is there and holds no file to copy.
    pub(crate) empty: Vec<PathBuf>,
    /// What reading the sources fails with, where it does.
    pub(crate) unread: Option<Fault>,
    pub(crate) write: Result<(), Fault>,
    pub(crate) existing: Result<Vec<Existing>, Fault>,
    pub(crate) remove: Result<(), Fault>,
    pub(crate) manifest: Result<Manifest, Fault>,
    pub(crate) extract: Result<(), Fault>,
    pub(crate) written: Mutex<Vec<PathBuf>>,
    pub(crate) removed: Mutex<Vec<String>>,
    pub(crate) extracted: Mutex<Vec<PathBuf>>,
    pub(crate) aimed: Mutex<Vec<Vec<String>>>,
    /// A file made unreadable as a baseline once the archive is staged, before what runs
    /// then.
    pub(crate) spoiling: Option<PathBuf>,
    /// Whether what it stages cannot take its place.
    pub(crate) unplaced: bool,
    /// Whether an archive is a directory whose services' files are put back.
    pub(crate) carrying: bool,
    /// The settings it holds, where it holds any.
    pub(crate) settings: Option<Held>,
    /// The file of keys it holds, where it holds one.
    pub(crate) keys: Option<String>,
    /// The record of what is installed it holds, where it holds one.
    pub(crate) installed: Option<String>,
}

/// The settings an archive holds.
pub(crate) enum Held {
    /// A file of this text.
    Text(String),
    /// Something in place of the file, so they cannot be written.
    Unwritable,
}

impl FakeArchive {
    /// What an unpacking of `src` into `areas` leaves beside them.
    fn set_beside(&self, src: &Path, areas: &[Area]) -> Result<Beside, Fault> {
        self.extract.clone()?;
        if let Some(spoiled) = &self.spoiling {
            let _ = std::fs::write(spoiled, "not a baseline");
        }
        self.reached(src, areas.iter().map(|area| area.within.clone()).collect());
        let mut beside = Beside::default();
        if self.carrying {
            beside.served = carried::served(src);
        }
        if self.unplaced {
            let nowhere = PathBuf::from("/lemonfiber/no/such/place");
            beside.places.push(Place::new(nowhere, false));
        }
        let ours = areas.iter().find(|area| area.within == "config");
        if let (Some(settings), Some(area)) = (&self.settings, ours) {
            let place = Place::merged(area.target.clone());
            let at = place.staged().join(".env");
            let _ = std::fs::create_dir_all(place.staged());
            let _ = match settings {
                Held::Text(text) => std::fs::write(at, text),
                Held::Unwritable => std::fs::create_dir(at),
            };
            beside.places.push(place);
        }
        if let (Some(keys), Some(area)) = (&self.keys, ours) {
            let place = Place::merged(area.target.clone());
            let _ = std::fs::create_dir_all(place.staged());
            let _ = std::fs::write(place.staged().join(crate::keys::FILE), keys);
            beside.places.push(place);
        }
        if let (Some(installed), Some(area)) = (&self.installed, ours) {
            let place = Place::merged(area.target.clone());
            let _ = std::fs::create_dir_all(place.staged());
            let at = place.staged().join(crate::config::paths::PLUGINS);
            let _ = std::fs::write(at, installed);
            beside.places.push(place);
        }
        Ok(beside)
    }

    /// An archive with ample room where every operation succeeds and no older backups
    /// exist to prune, holding a whole-stack manifest this build can restore.
    pub(crate) fn roomy() -> Self {
        Self {
            space: Ok(Space {
                needed: 10,
                available: ROOMY,
            }),
            absent: Vec::new(),
            empty: Vec::new(),
            unread: None,
            write: Ok(()),
            existing: Ok(Vec::new()),
            remove: Ok(()),
            manifest: Ok(manifest_of(CURRENT, SCHEMA)),
            extract: Ok(()),
            written: Mutex::new(Vec::new()),
            removed: Mutex::new(Vec::new()),
            extracted: Mutex::new(Vec::new()),
            aimed: Mutex::new(Vec::new()),
            spoiling: None,
            unplaced: false,
            settings: None,
            keys: None,
            installed: None,
            carrying: false,
        }
    }

    /// The same archive, putting back the files of the directory it is asked to unpack.
    pub(crate) fn carrying() -> Self {
        Self {
            carrying: true,
            ..Self::roomy()
        }
    }

    /// The same archive, holding a whole-stack manifest written by `version` in
    /// format `schema` — the two things a restore decides on before it overwrites.
    pub(crate) fn holding(version: &str, schema: u32) -> Self {
        Self {
            manifest: Ok(manifest_of(version, schema)),
            ..Self::roomy()
        }
    }

    /// The same archive, holding a manifest of the one service `name`'s configuration.
    pub(crate) fn of_service(name: &str) -> Self {
        let scope = Scope::Service {
            name: name.to_owned(),
        };
        let plan = backup::plan(&Grounds::carried(&paths()), &scope, &[]);
        Self {
            manifest: Ok(Manifest::describe(&plan, CURRENT, STAMPED, "/srv/media")),
            ..Self::roomy()
        }
    }

    /// The same archive, keeping the backups named, each with the instant it was taken.
    pub(crate) fn keeping_backups(kept: &[(&str, Instant)]) -> Self {
        Self {
            existing: Ok(kept
                .iter()
                .map(|(name, taken)| Existing {
                    name: (*name).to_owned(),
                    created_at: *taken,
                })
                .collect()),
            ..Self::roomy()
        }
    }

    /// The same archive, whose directory will not be read at all.
    pub(crate) fn unlistable() -> Self {
        Self {
            existing: Err(Fault::new("permission denied")),
            ..Self::roomy()
        }
    }

    /// What it was asked to unpack, in the order it was asked.
    pub(crate) fn extractions(&self) -> Vec<PathBuf> {
        self.extracted.lock().map(|e| e.clone()).unwrap_or_default()
    }

    /// The paths inside the archive each unpacking was told its entries must lie under.
    pub(crate) fn aims(&self) -> Vec<Vec<String>> {
        self.aimed.lock().map(|a| a.clone()).unwrap_or_default()
    }

    /// Where it was asked to write, in the order it was asked.
    pub(crate) fn writes(&self) -> Vec<PathBuf> {
        self.written.lock().map(|w| w.clone()).unwrap_or_default()
    }

    /// What it was asked to prune.
    pub(crate) fn removes(&self) -> Vec<String> {
        self.removed.lock().map(|r| r.clone()).unwrap_or_default()
    }

    /// Note that `src` was unpacked into areas whose entries lie under `within`.
    fn reached(&self, src: &Path, within: Vec<String>) {
        if let Ok(mut extracted) = self.extracted.lock() {
            extracted.push(src.to_path_buf());
        }
        if let Ok(mut aimed) = self.aimed.lock() {
            aimed.push(within);
        }
    }

    /// Both writers record the same way and answer the same script: what a test asks of
    /// this fake is where it was told to write, never which of the two ports asked.
    fn record(&self, dest: &Path) -> Result<(), Fault> {
        if let Ok(mut written) = self.written.lock() {
            written.push(dest.to_path_buf());
        }
        self.write.clone()
    }
}

/// The version a test restores against unless it is about a version gap.
pub(crate) const CURRENT: &str = "0.3.0";

/// A whole-stack manifest taken against `/srv/media`, as an archive carries one.
fn manifest_of(version: &str, schema: u32) -> Manifest {
    let plan = backup::plan(&Grounds::carried(&paths()), &Scope::WholeStack, &[]);
    let mut manifest = Manifest::describe(&plan, version, STAMPED, "/srv/media");
    manifest.schema = schema;
    manifest
}

#[async_trait]
impl Archive for FakeArchive {
    async fn space(&self, _dir: &Path, _items: &[Item]) -> Result<Space, Fault> {
        self.space.clone()
    }
    async fn found(&self, items: &[Item]) -> Result<Vec<Found>, Fault> {
        let look = |item: &Item| {
            if self.absent.contains(&item.source) {
                Found::Absent
            } else if self.empty.contains(&item.source) {
                Found::Empty
            } else {
                Found::Held
            }
        };
        self.unread
            .clone()
            .map_or_else(|| Ok(items.iter().map(look).collect()), Err)
    }
    async fn write(
        &self,
        dest: &Path,
        _manifest: &Manifest,
        _contents: crate::archive::Contents,
        _meter: std::sync::Arc<dyn crate::copying::Meter>,
    ) -> Result<(), Fault> {
        self.record(dest)
    }
    async fn write_files(&self, dest: &Path, _files: &[(String, String)]) -> Result<(), Fault> {
        self.record(dest)
    }
    async fn existing(&self, _dir: &Path) -> Result<Vec<Existing>, Fault> {
        self.existing.clone()
    }
    async fn remove(&self, _dir: &Path, name: &str) -> Result<(), Fault> {
        remove(self, _dir, name)
    }
}

#[async_trait]
impl Reader for FakeArchive {
    async fn read_manifest(&self, _src: &Path) -> Result<Manifest, Fault> {
        self.manifest.clone()
    }
    async fn staged(
        &self,
        src: &Path,
        areas: &[Area],
        _time: u64,
        _meter: std::sync::Arc<dyn crate::copying::Meter>,
    ) -> Result<Beside, Fault> {
        self.set_beside(src, areas)
    }

    fn opening(&self, src: &Path) -> Opening {
        carried::opening(src)
    }
}

/// A context that keeps its archives in a layout of its own on a real disk, through `vault`:
/// what a restore needs, which writes the record of how far it came there.
pub(crate) fn keeping_apart(ctx: crate::app::Ctx, vault: &Arc<FakeArchive>) -> crate::app::Ctx {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let next = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let layout = lemonfiber_fixtures::scratch::Scratch::new(&format!("archives-apart-{next}"));
    let paths = Paths::rooted(&layout.path().join("cfg"), &layout.path().join("data"));
    crate::test_support::Holds::holding(
        ctx.with_archives(Archiving {
            paths,
            vault: Arc::clone(vault) as Arc<dyn crate::archive::Vault>,
        }),
        layout,
    )
}

/// A context that keeps its archives in the shared layout, through `vault`.
///
/// The pair a capture and a restore both need, handed over the way a surface hands
/// it over — so what a test drives is the run holding an adapter, not a function
/// taking one.
pub(crate) fn keeping(ctx: crate::app::Ctx, vault: &Arc<FakeArchive>) -> crate::app::Ctx {
    ctx.with_archives(archiving(vault))
}

/// A scratch directory unique to one test, emptied first.
///
/// Unique per test and per process because these records land beside the environment file,
/// and two tests sharing one directory would each be reading what the other wrote.
pub(crate) fn scratch(name: &str) -> lemonfiber_fixtures::scratch::Scratch {
    lemonfiber_fixtures::scratch::Scratch::named(name)
}

/// A context whose environment file is in that scratch directory, so every record a test
/// drives lands somewhere of its own.
///
/// Shared rather than copied into each module that needs one: three copies of a context
/// builder are three places for a test to be set up subtly differently from the code it is
/// meant to be proving.
pub(crate) fn ctx_at(name: &str) -> crate::app::Ctx {
    let dir_scratch = scratch(name);
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let settings = crate::config::Settings {
        env_file: Some(dir.join(".env")),
        ..crate::config::Settings::default()
    };
    a_context()
        .holding(dir_scratch)
        .runner(std::sync::Arc::new(crate::test_support::Scripted(Ok(
            crate::test_support::spoke(""),
        ))))
        .settings(settings)
        .build()
}

fn remove(archive: &FakeArchive, _dir: &Path, name: &str) -> Result<(), Fault> {
    if let Ok(mut removed) = archive.removed.lock() {
        removed.push(name.to_owned());
    }
    archive.remove.clone()
}

/// The archives this fixture keeps: its paths, held by `vault`.
pub(crate) fn archiving(vault: &Arc<FakeArchive>) -> Archiving {
    Archiving {
        paths: paths(),
        vault: Arc::clone(vault) as Arc<dyn crate::archive::Vault>,
    }
}

/// A copy started on still clocks, keeping no reading.
pub(crate) fn unkept() -> crate::copying::Starting {
    crate::copying::Starting::on(
        lemonfiber_fixtures::ports::Stopped::at(STAMPED.seconds()),
        lemonfiber_fixtures::ports::Waited::started(),
        None,
        None,
    )
}
