//! A backup and a restore over a stack laid out on a real disk as an install lays it out,
//! each service's configuration where the project mounts it from.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber::archive::Tar;
use lemonfiber::carried::STACK;
use lemonfiber_core::app::restore::{self, Consent, Kept};
use lemonfiber_core::app::{dispatch, Command, Ctx, Removing};
use lemonfiber_core::archive::Archiving;
use lemonfiber_core::backup::run::{backup, Report};
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::config::Settings;
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::stack::Source;
use lemonfiber_core::uninstall::Tier;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::Reporting;

/// A machine whose stack is stopped, and the directory its project runs from.
struct Machine {
    ctx: Ctx,
    project: PathBuf,
    scratch: Scratch,
}

/// Write `text` at `path`, making each directory above it.
fn write(path: &Path, text: &str) {
    let _ = path.parent().map(std::fs::create_dir_all);
    assert!(std::fs::write(path, text).is_ok(), "{}", path.display());
}

impl Machine {
    /// Over the stack this build carries, or over one of the operator's own where `own`.
    fn laid_out(name: &str, own: bool) -> Self {
        let scratch = Scratch::named(name);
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
        let ctx = lemonfiber_testing::a_context()
            .engine(Arc::new(Reporting::holding(
                &["sonarr"],
                Lifecycle::Exited,
                Health::None,
            )))
            .over(source)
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
        }
    }

    /// What the file at `path` beneath the project holds, where it is there.
    fn read(&self, path: &str) -> Option<String> {
        std::fs::read_to_string(self.project.join(path)).ok()
    }

    /// The archive a backup of `service` wrote, or of everything where none is named.
    async fn taken(&self, service: Option<&str>) -> Report {
        match backup(&self.ctx, service.map(str::to_owned)).await {
            Ok(report) => report,
            Err(problem) => unreachable!("the backup was refused: {problem:?}"),
        }
    }

    /// Put `archive` back, agreed to.
    async fn put_back(&self, archive: &Path) {
        let restored = restore::run(
            &self.ctx,
            &Kept::At(archive.to_path_buf()),
            false,
            &Consent::Standing,
        )
        .await;
        assert!(
            restored.is_ok_and(|said| said.done.is_some()),
            "nothing was put back"
        );
    }
}

/// The name of every file inside the archive at `path`.
fn files(path: &Path) -> Vec<String> {
    let Ok(file) = std::fs::File::open(path) else {
        unreachable!("the backup wrote an archive")
    };
    let mut names: Vec<String> = tar::Archive::new(flate2::read::GzDecoder::new(file))
        .entries()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.header().entry_type().is_file())
        .filter_map(|entry| entry.path().ok().map(|path| path.display().to_string()))
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn a_backup_of_one_service_holds_its_files_and_a_restore_puts_them_where_it_is_mounted() {
    for (name, own) in [("one-carried", false), ("one-own", true)] {
        let machine = Machine::laid_out(name, own);
        let report = machine.taken(Some("sonarr")).await;
        assert_eq!(
            files(&report.path),
            ["manifest.json", "services/sonarr/config.xml"],
            "{name}"
        );

        for service in ["sonarr", "radarr"] {
            write(
                &machine
                    .project
                    .join("config")
                    .join(service)
                    .join("config.xml"),
                "changed since",
            );
        }
        machine.put_back(&report.path).await;

        assert_eq!(
            machine.read("config/sonarr/config.xml").as_deref(),
            Some("sonarr"),
            "{name}"
        );
        assert_eq!(
            machine.read("config/radarr/config.xml").as_deref(),
            Some("changed since"),
            "{name}"
        );
    }
}

#[tokio::test]
async fn a_backup_of_everything_holds_each_file_once_without_what_is_rebuilt_and_goes_back() {
    for (name, own) in [("whole-carried", false), ("whole-own", true)] {
        let machine = Machine::laid_out(name, own);
        let report = machine.taken(None).await;
        assert_eq!(
            files(&report.path),
            [
                "config/.env",
                "manifest.json",
                "services/radarr/config.xml",
                "services/sonarr/config.xml",
                "stack/compose.generated.yml",
                "stack/mounts/caddy/site/Caddyfile",
            ],
            "{name}"
        );

        let kept = [
            "config/sonarr/config.xml",
            "config/radarr/config.xml",
            "mounts/caddy/site/Caddyfile",
            "compose.generated.yml",
        ];
        let before = kept.map(|path| machine.read(path));
        for path in kept.iter().chain(&["theirs.txt"]) {
            write(&machine.project.join(path), "changed since");
        }
        machine.put_back(&report.path).await;

        assert_eq!(kept.map(|path| machine.read(path)), before, "{name}");
        assert_eq!(
            machine.read("theirs.txt").as_deref(),
            Some("changed since"),
            "{name}: a file of the operator's own was written over"
        );
        assert_eq!(
            std::fs::read_dir(machine.scratch.path())
                .map(Iterator::count)
                .ok(),
            Some(2 + usize::from(own)),
            "{name}"
        );
    }
}

#[tokio::test]
async fn a_backup_of_everything_names_the_one_service_whose_directory_is_empty() {
    let machine = Machine::laid_out("whole-one-empty", false);
    let emptied = machine.project.join("config/radarr/config.xml");
    assert!(std::fs::remove_file(&emptied).is_ok());

    let report = machine.taken(None).await;

    assert!(files(&report.path).contains(&"services/sonarr/config.xml".to_owned()));
    assert_eq!(report.missing, ["radarr configuration"]);
}

#[tokio::test]
async fn files_kept_where_the_backup_does_not_look_refuse_the_backup_and_the_removal() {
    let machine = Machine::laid_out("elsewhere", false);
    let elsewhere = machine.project.join("config-of-the-containers");
    assert!(std::fs::rename(machine.project.join("config"), &elsewhere).is_ok());

    for service in [Some("sonarr"), None] {
        let refused = backup(&machine.ctx, service.map(str::to_owned)).await;
        assert_eq!(
            refused.err().map(|problem| problem.code.as_str()),
            Some("BACKUP-9"),
            "{service:?}"
        );
    }
    let asked = Removing::surveying(Tier::Configuration).confirmed(true);
    let removed = dispatch(Command::Uninstall(asked), &machine.ctx).await;

    let refused = removed.err().map(|problem| format!("{problem:?}"));
    assert!(
        refused.is_some_and(|said| said.contains("not where they are looked for")),
        "the removal went on"
    );
    assert!(elsewhere.join("sonarr/config.xml").exists());
    assert!(machine.scratch.path().join("cfg/lemonfiber/.env").exists());
}

#[cfg(unix)]
#[tokio::test]
async fn a_backup_of_everything_holds_a_service_whose_directory_is_a_link() {
    let machine = Machine::laid_out("whole-linked", false);
    let linked = machine.project.join("config/sonarr");
    let elsewhere = machine.scratch.path().join("another-disk");
    assert!(std::fs::rename(&linked, &elsewhere).is_ok());
    assert!(std::os::unix::fs::symlink(&elsewhere, &linked).is_ok());

    let report = machine.taken(None).await;

    let held = files(&report.path);
    assert!(
        held.contains(&"services/sonarr/config.xml".to_owned()),
        "{held:?}"
    );
    assert!(
        !held.iter().any(|name| name.contains("MediaCover")),
        "{held:?}"
    );
}

#[tokio::test]
async fn a_backup_of_a_service_that_keeps_nothing_here_is_refused_and_writes_no_archive() {
    let machine = Machine::laid_out("one-empty", false);
    assert!(std::fs::create_dir_all(machine.project.join("config/lidarr/logs")).is_ok());

    for service in ["lidarr", "nobody"] {
        let refused = backup(&machine.ctx, Some(service.to_owned())).await;
        assert_eq!(
            refused.err().map(|problem| problem.code.to_string()),
            Some("BACKUP-8".to_owned()),
            "{service}"
        );
    }
    assert!(!machine
        .scratch
        .path()
        .join("share/lemonfiber/backups")
        .exists());
}

#[tokio::test]
async fn a_removal_of_the_configuration_leaves_no_lock_and_no_directory_behind() {
    let machine = Machine::laid_out("removed-whole", false);
    let configuration = machine.scratch.path().join("cfg/lemonfiber");
    let asked = Removing::surveying(Tier::Configuration).confirmed(true);

    let removed = dispatch(Command::Uninstall(asked), &machine.ctx).await;

    assert!(removed.is_ok(), "{:?}", removed.err());
    assert!(!configuration.exists(), "something was left or made again");
}
