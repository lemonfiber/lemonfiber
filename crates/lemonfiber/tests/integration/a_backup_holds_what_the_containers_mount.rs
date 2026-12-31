//! A backup and a restore over a stack laid out on a real disk as an install lays it out,
//! each service's configuration where the project mounts it from.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_core::app::{dispatch, Command, Outcome, Removing};
use lemonfiber_core::backup::run::backup;
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::stored;
use lemonfiber_core::uninstall::{Removal, Tier, Uninstall};
use lemonfiber_fixtures::support::Reporting;

use crate::laid_out::{files, write, Machine};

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
                "mounts/caddy/site/Caddyfile",
                "services/radarr/config.xml",
                "services/sonarr/config.xml",
                "stack/compose.generated.yml",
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
        let done = machine.put_back(&report.path).await;

        let goes_on: Vec<&str> = done.outdated.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(goes_on, ["ui"], "{name}");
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

/// On a machine that has neither lemonfiber's configuration nor the project yet, a backup of
/// everything goes back whole.
#[tokio::test]
async fn a_backup_of_everything_goes_back_where_nothing_was_set_up() {
    let machine = Machine::laid_out("onto-nothing", false);
    let report = machine.taken(None).await;
    let configuration = machine.scratch.path().join("cfg/lemonfiber");
    let every = || (beneath(&machine.project), beneath(&configuration));
    let kept = ["config/sonarr/config.xml", "config/radarr/config.xml"];
    let before = kept.map(|path| machine.read(path));
    for gone in [&machine.project, &configuration] {
        assert!(std::fs::remove_dir_all(gone).is_ok(), "{}", gone.display());
    }
    assert_eq!(every(), (Vec::new(), Vec::new()));

    let _ = machine.put_back(&report.path).await;

    assert_eq!(kept.map(|path| machine.read(path)), before);
    assert!(before.iter().all(Option::is_some), "{before:?}");
    assert_eq!(
        std::fs::read_to_string(configuration.join(".env")).ok(),
        Some("PUID=1000\n".to_owned())
    );
    assert_eq!(machine.aside(), Vec::<String>::new());
}

/// A service's directory or a file of the stack that leads nowhere is not left out in silence.
#[cfg(unix)]
#[tokio::test]
async fn a_link_that_leads_nowhere_refuses_the_backup_naming_it() {
    for (name, path) in [
        ("lost-service", "config/sonarr"),
        ("lost-file", "compose.generated.yml"),
    ] {
        let machine = Machine::laid_out(name, false);
        let at = machine.project.join(path);
        let gone = std::fs::remove_dir_all(&at).or_else(|_| std::fs::remove_file(&at));
        assert!(gone.is_ok(), "{path}");
        assert!(std::os::unix::fs::symlink("/lemonfiber/nowhere", &at).is_ok());

        let refused = backup(&machine.ctx, None).await.err();

        assert!(
            refused
                .as_ref()
                .is_some_and(|problem| format!("{problem:?}").contains(path)),
            "{refused:?}"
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

/// Where the operator keeps a service's directory on another disk through a link, a restore puts
/// the files on that disk and leaves the link, whether the backup is from before it or not. Where
/// that disk is not there, nothing is put anywhere.
#[cfg(unix)]
#[tokio::test]
async fn a_restore_puts_files_where_a_link_of_the_operators_leads_and_leaves_the_link() {
    for is_linked_before in [false, true] {
        let machine = Machine::laid_out(&format!("restored-linked-{is_linked_before}"), false);
        let kept = ["config/sonarr/config.xml", "mounts/caddy/site/Caddyfile"];
        let before = kept.map(|file| machine.read(file));
        let disk = machine.scratch.path().join("another-disk");
        assert!(std::fs::create_dir(&disk).is_ok());
        let links = [("config/sonarr", "sonarr"), ("mounts/caddy", "caddy")];
        let link = || {
            for (at, name) in links {
                let (at, to) = (machine.project.join(at), disk.join(name));
                assert!(std::fs::rename(&at, &to).is_ok());
                assert!(std::os::unix::fs::symlink(&to, &at).is_ok());
            }
        };
        if is_linked_before {
            link();
        }
        let taken = machine.taken(None).await;
        if !is_linked_before {
            link();
        }
        for file in kept {
            write(&machine.project.join(file), "changed since");
        }

        machine.put_back(&taken.path).await;

        assert_eq!(kept.map(|file| machine.read(file)), before);
        for (at, name) in links {
            let to = std::fs::read_link(machine.project.join(at));
            assert_eq!(to.ok(), Some(disk.join(name)), "{is_linked_before}");
        }
        assert_eq!(beneath(&disk), ["caddy", "sonarr"], "{is_linked_before}");

        let away = machine.scratch.path().join("away");
        assert!(std::fs::rename(&disk, &away).is_ok());
        let refused = machine.asked_back(&taken.path).await.err();
        assert!(
            refused.is_some_and(|why| {
                let named = why.detail.unwrap_or_default();
                named.contains("a link that leads nowhere")
            }),
            "{is_linked_before}"
        );
        for (at, name) in links {
            let to = std::fs::read_link(machine.project.join(at));
            assert_eq!(to.ok(), Some(disk.join(name)), "{is_linked_before}");
        }
        assert!(!disk.exists());
    }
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
pub(super) fn beneath(directory: &Path) -> Vec<String> {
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
pub(super) async fn taken_off(machine: &Machine, tier: Tier) -> Uninstall {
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

/// `machine`, every service it holds files of running and healthy.
fn healthy(mut machine: Machine) -> Machine {
    let services = ["sonarr", "radarr", "caddy"];
    let engine = Reporting::holding(&services, Lifecycle::Running, Health::Healthy);
    machine.ctx.seams.engine = Arc::new(engine);
    machine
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
        match dispatch(
            Command::Forget {
                confirm,
                unseen: None,
            },
            &machine.ctx,
        )
        .await
        {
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
    assert_eq!(beneath(&backups).len(), 9, "one service is not everything");
    machine.put_back(&before).await;
    let machine = machine.anew(10);
    let _ = machine.taken(None).await;
    assert!(before.exists(), "nothing put back has been healthy yet");
    let machine = healthy(machine);
    let looked = dispatch(Command::Status { forms: Vec::new() }, &machine.ctx).await;
    assert!(looked.is_ok(), "{looked:?}");
    let machine = machine.anew(11);
    let _ = machine.taken(None).await;
    assert!(!before.exists(), "it is counted again once that is healthy");
}

/// A restore of everything leaves the locks the runs are kept apart by alone, so one that is held
/// meanwhile still keeps a run out, and puts back what the runs left beside them.
#[tokio::test]
async fn a_restore_of_everything_leaves_a_lock_that_is_held_in_force() {
    let machine = Machine::laid_out("lock-held", false);
    let root = machine.scratch.path();
    let paths = Paths::rooted(&root.join("cfg"), &root.join("share"));
    let left = paths.scheduled().join("recyclarr.json");
    write(&left, "as it was backed up");
    let report = machine.taken(None).await;
    write(&left, "since");
    let lock = paths.run_locks().join("of-nobody.lock");
    write(&lock, "");
    let held = std::fs::File::options().write(true).open(&lock);
    assert!(held.as_ref().is_ok_and(|held| held.try_lock().is_ok()));

    machine.put_back(&report.path).await;

    assert_eq!(
        std::fs::read_to_string(&left).ok().as_deref(),
        Some("as it was backed up")
    );
    let asked = std::fs::File::options().write(true).open(&lock);
    assert!(asked.is_ok_and(|asked| asked.try_lock().is_err()));
}
