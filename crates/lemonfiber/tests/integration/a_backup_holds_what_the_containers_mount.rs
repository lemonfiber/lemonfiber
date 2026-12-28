//! A backup and a restore over a stack laid out on a real disk as an install lays it out,
//! each service's configuration where the project mounts it from.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber::archive::Tar;
use lemonfiber::carried::STACK;
use lemonfiber_core::app::restore::{self, Consent, Kept};
use lemonfiber_core::app::{dispatch, Command, Ctx, Outcome, Removing, Restoring};
use lemonfiber_core::archive::Archiving;
use lemonfiber_core::backup::run::{backup, Report};
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::config::Settings;
use lemonfiber_core::instant::Instant;
use lemonfiber_core::plugin::{Installed, Register};
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::stack::Source;
use lemonfiber_core::stored;
use lemonfiber_core::uninstall::{Removal, Tier, Uninstall};
use lemonfiber_fixtures::ports::Stopped;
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
        Self::over(Scratch::named(name), own, 0)
    }

    /// Set up again where this one was, `seconds` later.
    fn anew(self, seconds: u64) -> Self {
        Self::over(self.scratch, false, seconds)
    }

    /// Laid out beneath `scratch`, `seconds` into the day.
    fn over(scratch: Scratch, own: bool, seconds: u64) -> Self {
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

/// The name of everything in `directory`.
fn beneath(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The removal `tier` names, read and then agreed to over `machine`.
async fn taken_off(machine: &Machine, tier: Tier) -> Uninstall {
    let read = dispatch(Command::Uninstall(Removing::surveying(tier)), &machine.ctx).await;
    let Ok(Outcome::Uninstall(read)) = read else {
        unreachable!("the removal was not read: {read:?}")
    };
    let agreement = (tier == Tier::Media).then_some(read.manifest.agreement);
    let asked = Removing::surveying(tier)
        .confirmed(true)
        .agreeing(agreement);
    match dispatch(Command::Uninstall(asked), &machine.ctx).await {
        Ok(Outcome::Uninstall(report)) => report,
        other => unreachable!("the removal was refused: {other:?}"),
    }
}

#[tokio::test]
async fn a_new_install_is_put_back_from_the_backup_a_removal_makes_and_leaves() {
    for (name, tier) in [
        ("round-configuration", Tier::Configuration),
        ("round-media", Tier::Media),
    ] {
        let machine = Machine::laid_out(name, false);
        let share = machine.scratch.path().join("share/lemonfiber");
        let older = share.join("backups/lemonfiber-full-1.tar.gz");
        write(&older, "an earlier archive");
        write(&share.join("copying.json"), "{}");

        let report = taken_off(&machine, tier).await;

        let (Removal::Complete { backups, .. } | Removal::Partial { backups, .. }) = report.removal
        else {
            unreachable!("nothing was removed: {name}")
        };
        let Some(left) = backups else {
            unreachable!("no backup is named: {name}")
        };
        assert_eq!(left.archives, 2, "{name}");
        assert!(older.exists(), "{name}: the earlier one stays too");
        if tier == Tier::Configuration {
            assert_eq!(beneath(&share), ["backups"], "{name}");
            assert!(!machine.scratch.path().join("cfg/lemonfiber").exists());
        }

        let fresh = Machine::laid_out(&format!("{name}-again"), false);
        write(&fresh.project.join("config/sonarr/config.xml"), "fresh");
        write(&fresh.scratch.path().join("cfg/lemonfiber/.env"), "");
        let archive = left.newest.map(PathBuf::from).unwrap_or_default();
        fresh.put_back(&archive).await;

        assert_eq!(
            fresh.read("config/sonarr/config.xml").as_deref(),
            Some("sonarr"),
            "{name}"
        );
        let settings = fresh.scratch.path().join("cfg/lemonfiber/.env");
        assert_eq!(
            std::fs::read_to_string(settings).ok().as_deref(),
            Some("PUID=1000\n"),
            "{name}"
        );
    }
}

#[tokio::test]
async fn a_removal_that_keeps_the_configuration_makes_no_backup_and_leaves_every_file() {
    for (name, tier) in [("kept-stop", Tier::Stop), ("kept-services", Tier::Services)] {
        let machine = Machine::laid_out(name, false);
        let report = taken_off(&machine, tier).await;

        assert_eq!(report.manifest.backups, None, "{name}");
        assert_eq!(
            machine.read("config/sonarr/config.xml").as_deref(),
            Some("sonarr"),
            "{name}"
        );
        assert!(!machine
            .scratch
            .path()
            .join("share/lemonfiber/backups")
            .exists());
    }
}

/// The backups a finished removal says it left, and what it says went.
fn left_by(report: Uninstall) -> (Vec<String>, lemonfiber_core::uninstall::Backups) {
    match report.removal {
        Removal::Complete {
            gone,
            backups: Some(backups),
            ..
        } => (gone, backups),
        other => unreachable!("the removal did not finish: {other:?}"),
    }
}

/// The file at `path` last written on the day numbered `day`.
fn made_on(path: &Path, day: u64) {
    let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(day * 24 * 60 * 60);
    let dated = std::fs::File::options()
        .write(true)
        .open(path)
        .and_then(|file| file.set_modified(at));
    assert!(dated.is_ok(), "{}", path.display());
}

/// `machine`, whose engine holds no container any more.
fn without_containers(mut machine: Machine) -> Machine {
    let engine = Reporting::holding(&[], Lifecycle::Exited, Health::None);
    machine.ctx.seams.engine = Arc::new(engine);
    machine
}

#[tokio::test]
async fn a_second_removal_says_only_the_backups_are_left_and_makes_none_of_nothing() {
    for tier in [Tier::Configuration, Tier::Media] {
        let machine = Machine::laid_out(&format!("twice-{}", tier.name()), false);
        let _ = taken_off(&machine, Tier::Configuration).await;
        let machine = without_containers(machine);
        let share = machine.scratch.path().join("share/lemonfiber");
        write(&share.join("backups/notes.txt"), "what I kept these for");
        let kept = beneath(&share.join("backups"));

        let read = dispatch(Command::Uninstall(Removing::surveying(tier)), &machine.ctx).await;
        let Ok(Outcome::Uninstall(read)) = read else {
            unreachable!("the removal was not read: {read:?}")
        };
        assert!(read.manifest.backups.is_some_and(|left| left.alone));
        assert_eq!(read.manifest.backup, None);
        assert!(read.manifest.items.iter().all(|item| !item.goes()));

        let report = taken_off(&machine, tier).await;
        assert!(
            matches!(&report.removal, Removal::Complete { credentials, not_backed_up: false, .. }
                if credentials.is_empty()),
            "{:?}",
            report.removal
        );
        let (gone, left) = left_by(report);

        assert_eq!(gone, Vec::<String>::new());
        assert!(left.alone);
        assert_eq!(left.archives, 1);
        assert_eq!(beneath(&share.join("backups")), kept, "another was made");
        assert_eq!(beneath(&share), ["backups"]);
        assert!(!machine.scratch.path().join("cfg/lemonfiber").exists());
    }
}

#[tokio::test]
async fn forgetting_after_a_removal_names_the_backups_as_all_there_is_and_takes_them() {
    let machine = Machine::laid_out("forgotten-after", false);
    let _ = taken_off(&machine, Tier::Configuration).await;
    let share = machine.scratch.path().join("share/lemonfiber");

    let mut said = Vec::new();
    for confirm in [false, true] {
        match dispatch(Command::Forget { confirm }, &machine.ctx).await {
            Ok(Outcome::Stored(report)) => said.push(report),
            other => unreachable!("forgetting was refused: {other:?}"),
        }
    }

    for report in &said {
        let named: Vec<&str> = report.kept.iter().map(|kept| kept.at.as_str()).collect();
        assert_eq!(named, [share.join("backups").display().to_string()]);
        assert_eq!(report.roots.len(), 1);
        assert_eq!(
            report.only_backups.as_ref().map(|left| left.archives),
            Some(1)
        );
        assert!(report.backup.contains("Nothing else on this machine"));
    }
    assert_eq!(
        said.last().map(|report| &report.removal),
        Some(&stored::Removal::Done {
            gone: vec![share.display().to_string()],
            left: Vec::new()
        })
    );
    assert!(!share.exists());
    assert!(!machine.scratch.path().join("cfg/lemonfiber").exists());
}

#[tokio::test]
async fn a_new_install_leaves_the_newest_backup_from_before_a_removal_until_it_is_put_back() {
    let machine = Machine::laid_out("from-before", false);
    let backups = machine.scratch.path().join("share/lemonfiber/backups");
    write(&backups.join("lemonfiber-full-1.tar.gz"), "an earlier one");
    let (_, left) = left_by(taken_off(&machine, Tier::Configuration).await);
    let before = left.newest.map(PathBuf::from).unwrap_or_default();
    let marked: Vec<PathBuf> = left
        .marked
        .iter()
        .map(|one| backups.join(&one.name))
        .collect();
    assert_eq!(marked, std::slice::from_ref(&before));
    let made = left.marked.first().and_then(|one| one.made);
    assert!(made.is_some());
    assert_eq!(made, left.newest_made);

    made_on(&backups.join("lemonfiber-full-1.tar.gz"), 1);
    made_on(&before, 2);
    let mut machine = machine;
    for day in 3..=9_u64 {
        machine = machine.anew(day);
        made_on(&machine.taken(None).await.path, day);
    }

    assert!(before.exists(), "the one from before was pruned");
    assert!(!backups.join("lemonfiber-full-1.tar.gz").exists());
    let archives = |names: Vec<String>| {
        names
            .iter()
            .filter(|name| name.ends_with(".tar.gz"))
            .count()
    };
    assert_eq!(archives(beneath(&backups)), 6);

    let one = machine.taken(Some("sonarr")).await;
    machine.put_back(&one.path).await;
    assert_eq!(beneath(&backups).len(), 8, "one service is not everything");
    machine.put_back(&before).await;
    let machine = machine.anew(10);
    let _ = machine.taken(None).await;
    assert!(!before.exists(), "it is counted again once it is put back");
}

/// What a service of a plugin holds before an update of it, once the update has begun, and in
/// a backup.
const BEFORE: &str = "from before the update";
const HALF_WAY: &str = "as the update left it";
const BACKED_UP: &str = "as it was backed up";

/// A plugin of this build with a service of its own id.
fn a_plugin() -> Installed {
    let found = lemonfiber_testing::adapted::installed_parts()
        .into_iter()
        .find(|one| {
            one.services
                .iter()
                .any(|placed| placed.service == one.plugin)
        });
    let Some(found) = found else {
        unreachable!("this build installs a plugin with a service of its own id")
    };
    found
}

/// The machine named `name` with `plugin` on its record and its service holding `BACKED_UP`,
/// and the backup of everything taken then.
async fn backed_up(name: &str, plugin: &Installed) -> (Machine, Report) {
    let machine = Machine::laid_out(name, false);
    let mut register = Register::empty();
    assert!(register.record(plugin.clone()).is_ok());
    write(&record(&machine), &register.to_json().unwrap_or_default());
    write(&data(&machine, plugin), BACKED_UP);
    let report = machine.taken(None).await;
    (machine, report)
}

/// Where `machine` keeps the record of what is installed.
fn record(machine: &Machine) -> PathBuf {
    machine.scratch.path().join("cfg/lemonfiber/plugins.json")
}

/// The file the service of `plugin` keeps its data in.
fn data(machine: &Machine, plugin: &Installed) -> PathBuf {
    let config = machine.project.join("config").join(&plugin.plugin);
    config.join("data.txt")
}

/// Leave an update of `plugin` cut off on `machine`: its service's data half-way, and the
/// version from before kept with the data it had.
fn cut_off(machine: &Machine, plugin: &Installed) {
    let id = &plugin.plugin;
    let earlier = machine
        .scratch
        .path()
        .join("share/lemonfiber/plugin-earlier");
    let kept = earlier.join(format!("{id}.coming"));
    let mut to = plugin.clone();
    "99.0.0".clone_into(&mut to.version);
    let mut state = serde_json::Map::new();
    state.insert(id.clone(), serde_json::json!(["config"]));
    let about = serde_json::json!({
        "stamp": Instant::from_seconds(1),
        "was": plugin,
        "to": to,
        "claimed": [],
        "credentials": {},
        "withdrawn": [],
        "shut": [],
        "state": state,
    });
    write(&kept.join("about.json"), &about.to_string());
    let copy = kept.join("state").join(format!("{id}.tar.gz"));
    let _ = copy.parent().map(std::fs::create_dir_all);
    let Ok(file) = std::fs::File::create(&copy) else {
        unreachable!("the copy is written beneath the machine")
    };
    let packing = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
    let mut archive = tar::Builder::new(packing);
    let owned = |mode| {
        let mut header = tar::Header::new_gnu();
        header.set_uid(1000);
        header.set_gid(1000);
        header.set_mode(mode);
        header.set_mtime(1);
        header
    };
    let mut directory = owned(0o700);
    directory.set_entry_type(tar::EntryType::Directory);
    directory.set_size(0);
    let mut file = owned(0o600);
    file.set_size(u64::try_from(BEFORE.len()).unwrap_or_default());
    let within = format!("config/{id}");
    let packed = archive
        .append_data(&mut directory, &within, std::io::empty())
        .and_then(|()| {
            archive.append_data(&mut file, format!("{within}/data.txt"), BEFORE.as_bytes())
        })
        .and_then(|()| archive.into_inner())
        .and_then(flate2::write::GzEncoder::finish);
    assert!(packed.is_ok(), "{packed:?}");
    write(&data(machine, plugin), HALF_WAY);
}

/// Ask `machine` for a start, which settles an update that was cut off before anything else.
async fn next_command(machine: &Machine) {
    let up = Command::Up {
        forms: vec!["library".to_owned()],
        offer: None,
    };
    let _ = dispatch(up, &machine.ctx).await;
}

/// An update that was cut off is put back by the next command, and by none once a whole backup
/// was restored over it: the restored record and the restored data stay, whether the record
/// was there before the restore or gone.
#[tokio::test(start_paused = true)]
async fn a_whole_restore_over_an_update_that_was_cut_off_is_what_stays() {
    let plugin = a_plugin();
    let holds = |machine: &Machine| std::fs::read_to_string(data(machine, &plugin)).ok();

    let (unrestored, _) = backed_up("half-way-unrestored", &plugin).await;
    cut_off(&unrestored, &plugin);
    next_command(&unrestored).await;
    assert_eq!(holds(&unrestored).as_deref(), Some(BEFORE));

    for (name, recorded) in [("half-way-recorded", true), ("half-way-lost", false)] {
        let (machine, report) = backed_up(name, &plugin).await;
        cut_off(&machine, &plugin);
        if !recorded {
            assert!(std::fs::remove_file(record(&machine)).is_ok());
        }

        let restore = Command::Restore(Restoring {
            archive: Kept::At(report.path),
            repoint: false,
            consent: Consent::Standing,
        });
        let restored = match dispatch(restore, &machine.ctx).await {
            Ok(Outcome::Restore(restored)) => restored.done,
            other => unreachable!("{name}: nothing was put back: {other:?}"),
        };
        next_command(&machine).await;

        assert_eq!(holds(&machine).as_deref(), Some(BACKED_UP), "{name}");
        let register = std::fs::read_to_string(record(&machine)).unwrap_or_default();
        let version = Register::parse(&register)
            .ok()
            .and_then(|held| held.holds(&plugin.plugin).map(|one| one.version.clone()));
        assert_eq!(version.as_deref(), Some(plugin.version.as_str()), "{name}");
        let aside = restored.map(|done| done.set_aside).unwrap_or_default();
        assert_eq!(aside.len(), 1, "{name}");
        for one in aside {
            assert_eq!(one.plugin, plugin.plugin, "{name}");
            assert!(Path::new(&one.at).join("about.json").exists(), "{one:?}");
        }
    }
}
