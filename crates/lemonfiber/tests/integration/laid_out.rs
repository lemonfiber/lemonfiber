//! A stack laid out on a real disk as an install lays it out, stopped, with somewhere to
//! keep its backups.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber::archive::Tar;
use lemonfiber::carried::STACK;
use lemonfiber_core::app::restore::{self, Consent, Kept, Restoration};
use lemonfiber_core::app::Ctx;
use lemonfiber_core::archive::Archiving;
use lemonfiber_core::backup::run::{backup, Report};
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::config::Settings;
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::stack::Source;
use lemonfiber_fixtures::handing::Handing;
use lemonfiber_fixtures::ports::Stopped;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::Reporting;

/// A machine whose stack is stopped, and the directory its project runs from.
pub(crate) struct Machine {
    pub(crate) ctx: Ctx,
    pub(crate) project: PathBuf,
    pub(crate) scratch: Scratch,
    /// The engine its services' files are handed over by.
    pub(crate) engine: Arc<Handing>,
}

/// Write `text` at `path`, making each directory above it.
pub(crate) fn write(path: &Path, text: &str) {
    let _ = path.parent().map(std::fs::create_dir_all);
    assert!(std::fs::write(path, text).is_ok(), "{}", path.display());
}

impl Machine {
    /// Over the stack this build carries, or over one of the operator's own where `own`.
    pub(crate) fn laid_out(name: &str, own: bool) -> Self {
        Self::over(Scratch::named(name), own, 0)
    }

    /// Set up again where this one was, `seconds` later.
    pub(crate) fn anew(self, seconds: u64) -> Self {
        Self::over(self.scratch, false, seconds)
    }

    /// The same machine as it stands, `seconds` into the day.
    pub(crate) fn later(mut self, seconds: u64) -> Self {
        self.ctx.seams.clock = Stopped::into_today(seconds);
        self
    }

    /// Laid out beneath `scratch`, `seconds` into the day.
    pub(crate) fn over(scratch: Scratch, own: bool, seconds: u64) -> Self {
        let paths = Paths::rooted(&scratch.path().join("cfg"), &scratch.path().join("share"));
        let materialised = scratch.path().join("share/lemonfiber/stack");
        let (source, project) = if own {
            let directory = scratch.path().join("their-stack");
            lemonfiber_fixtures::stack::manifest_into(&directory);
            write(&directory.join("theirs.txt"), "as they keep it");
            let kept = Box::leak(directory.clone().into_boxed_path());
            (Source::External(kept), directory)
        } else {
            (Source::Embedded(&STACK), materialised.clone())
        };
        write(&scratch.path().join("cfg/lemonfiber/.env"), "PUID=1000\n");
        write(&project.join("compose.generated.yml"), "services: {}\n");
        write(&project.join("mounts/caddy/site/Caddyfile"), "respond ok");
        for service in ["sonarr", "radarr"] {
            let config = project.join("config").join(service);
            write(&config.join("config.xml"), service);
            write(&config.join("MediaCover/1/poster.jpg"), "a picture");
        }
        let engine = Handing::willing();
        let ctx = lemonfiber_testing::a_context()
            .trees(Arc::clone(&engine) as Arc<dyn lemonfiber_core::ports::docker::Trees>)
            .engine(Arc::new(Reporting::holding(
                &["sonarr"],
                Lifecycle::Exited,
                Health::None,
            )))
            .over(source)
            .clock(Stopped::into_today(seconds))
            .settings(Settings {
                env_file: Some(paths.env_file()),
                stack_dir: Some(materialised),
                ..Settings::default()
            })
            .build()
            .with_archives(Archiving {
                paths,
                vault: Arc::new(Tar),
            });
        Self {
            ctx,
            project,
            scratch,
            engine,
        }
    }

    /// What the file at `path` beneath the project holds, where it is there.
    pub(crate) fn read(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(self.project.join(path)).ok()
    }

    /// The archive a backup of `service` wrote, or of everything where none is named.
    pub(crate) async fn taken(&self, service: Option<&str>) -> Report {
        match backup(&self.ctx, service.map(str::to_owned)).await {
            Ok(report) => report,
            Err(problem) => unreachable!("the backup was refused: {problem:?}"),
        }
    }

    /// What asking for `archive` back, agreed to, came to.
    pub(crate) async fn asked_back(
        &self,
        archive: &Path,
    ) -> Result<Restoration, Box<lemonfiber_core::error::Problem>> {
        self.answered(archive, &Consent::Standing).await
    }

    /// What asking for `archive` back came to, where `consent` was given.
    pub(crate) async fn answered(
        &self,
        archive: &Path,
        consent: &Consent,
    ) -> Result<Restoration, Box<lemonfiber_core::error::Problem>> {
        let archive = Kept::At(archive.to_path_buf());
        restore::run(&self.ctx, &archive, false, (consent, None)).await
    }

    /// Put `archive` back, agreed to.
    pub(crate) async fn put_back(&self, archive: &Path) -> restore::Report {
        match self.asked_back(archive).await.map(|said| said.done) {
            Ok(Some(done)) => done,
            other => unreachable!("nothing was put back: {other:?}"),
        }
    }

    /// Everything a restore named beside or in what it replaced that still stands.
    pub(crate) fn aside(&self) -> Vec<String> {
        let config = self.scratch.path().join("cfg/lemonfiber");
        let within = ["", "config", "mounts"].map(|tree| self.project.join(tree));
        let mut left: Vec<String> = within
            .iter()
            .chain([&config])
            .flat_map(|within| std::fs::read_dir(within).into_iter().flatten().flatten())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| lemonfiber_core::held::switching::Place::is_ours(name))
            .collect();
        left.sort();
        left
    }
}

/// Each entry inside the archive at `path`: its name, its header and what it holds.
pub(crate) fn entries(path: &Path) -> Vec<(String, tar::Header, String)> {
    let Ok(file) = std::fs::File::open(path) else {
        unreachable!("the backup wrote an archive")
    };
    let mut read = Vec::new();
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(file));
    for mut entry in archive.entries().into_iter().flatten().flatten() {
        let name = entry
            .path()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        let mut text = Vec::new();
        assert!(std::io::copy(&mut entry, &mut text).is_ok(), "{name}");
        let text = String::from_utf8_lossy(&text).into_owned();
        read.push((name, entry.header().clone(), text));
    }
    read
}

/// The name of every file inside the archive at `path`.
pub(crate) fn files(path: &Path) -> Vec<String> {
    let mut names: Vec<String> = entries(path)
        .into_iter()
        .filter(|(_, header, _)| header.entry_type().is_file())
        .map(|(name, _, _)| name)
        .collect();
    names.sort();
    names
}
