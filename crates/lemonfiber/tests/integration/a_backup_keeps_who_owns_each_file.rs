//! What a backup holds of each file a service keeps, whoever owns it, and what it says of
//! what it does not hold.

use std::path::Path;

use lemonfiber_core::backup::run::backup;
use tar::EntryType;

use crate::laid_out::{entries, write, Machine};

/// The user, the group and the mode the archive at `path` gives `name`.
fn kept(path: &Path, name: &str) -> Option<(u64, u64, u32)> {
    let header = entries(path)
        .into_iter()
        .find(|(entry, _, _)| entry == name)?
        .1;
    Some((header.uid().ok()?, header.gid().ok()?, header.mode().ok()?))
}

/// What the archive at `path` holds as `name`.
fn text(path: &Path, name: &str) -> Option<String> {
    let found = entries(path)
        .into_iter()
        .find(|(entry, _, _)| entry == name)?;
    (found.1.entry_type() == EntryType::Regular).then_some(found.2)
}

#[tokio::test]
async fn each_file_is_held_with_the_owner_the_group_and_the_mode_it_has() {
    let machine = Machine::laid_out("kept-owners", false);
    let database = machine.project.join("mounts/sonarr/state/sonarr.db");
    write(&database, "rows");
    machine.engine.give(&database, (911, 1911, 0o640));
    let configuration = machine.project.join("config/sonarr");
    machine.engine.give(&configuration, (911, 911, 0o2750));

    for service in [Some("sonarr"), None] {
        let report = machine.taken(service).await;

        assert_eq!(
            kept(&report.path, "mounts/sonarr/state/sonarr.db"),
            Some((911, 1911, 0o640)),
            "{service:?}"
        );
        assert_eq!(
            text(&report.path, "mounts/sonarr/state/sonarr.db").as_deref(),
            Some("rows"),
            "{service:?}"
        );
        assert_eq!(
            kept(&report.path, "services/sonarr"),
            Some((911, 911, 0o2750)),
            "{service:?}"
        );
    }
}

#[tokio::test]
async fn a_service_with_nothing_but_a_mount_tree_is_backed_up_by_itself() {
    let machine = Machine::laid_out("kept-mounted", false);

    let report = machine.taken(Some("caddy")).await;

    assert_eq!(
        text(&report.path, "mounts/caddy/site/Caddyfile").as_deref(),
        Some("respond ok")
    );
}

/// A file with two names is held whole under each, and comes back under both.
#[tokio::test]
async fn a_file_with_two_names_is_held_under_each_and_comes_back_under_both() {
    let machine = Machine::laid_out("kept-two-names", false);
    let config = machine.project.join("config/sonarr");
    assert!(std::fs::hard_link(config.join("config.xml"), config.join("z.xml")).is_ok());

    let report = machine.taken(Some("sonarr")).await;
    for name in ["config.xml", "z.xml"] {
        assert_eq!(
            text(&report.path, &format!("services/sonarr/{name}")).as_deref(),
            Some("sonarr"),
            "{name}"
        );
        assert!(std::fs::remove_file(config.join(name)).is_ok());
    }
    let _ = machine.put_back(&report.path).await;

    for name in ["config.xml", "z.xml"] {
        let back = machine.read(&format!("config/sonarr/{name}"));
        assert_eq!(back.as_deref(), Some("sonarr"), "{name}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_is_named_and_left_out_and_is_not_a_file_to_back_up() {
    let machine = Machine::laid_out("kept-links", false);
    let link = |at: &str| {
        let at = machine.project.join(at);
        assert!(at
            .parent()
            .is_some_and(|above| std::fs::create_dir_all(above).is_ok()));
        assert!(std::os::unix::fs::symlink("elsewhere", at).is_ok());
    };
    link("config/sonarr/current");
    link("config/linked/only");

    let report = machine.taken(None).await;
    let refused = backup(&machine.ctx, Some("linked".to_owned())).await.err();

    let named: Vec<String> = report
        .left_out
        .iter()
        .flat_map(|one| &one.paths)
        .map(|path| path.display().to_string())
        .collect();
    assert_eq!(named, ["services/linked/only", "services/sonarr/current"]);
    let held = entries(&report.path);
    assert!(!held.iter().any(|(name, _, _)| named.contains(name)));
    assert_eq!(
        refused.map(|problem| problem.code.to_string()).as_deref(),
        Some("BACKUP-8")
    );
}

#[tokio::test]
async fn a_backup_the_engine_stops_handing_files_over_for_is_refused_and_leaves_no_archive() {
    for (answers, code) in [(0, "BACKUP-9"), (1, "BACKUP-2")] {
        let machine = Machine::laid_out(&format!("kept-stopped-{answers}"), false);
        machine.engine.stopping_after(answers);

        let refused = backup(&machine.ctx, Some("sonarr".to_owned())).await.err();

        assert_eq!(
            refused
                .as_ref()
                .map(|problem| problem.code.to_string())
                .as_deref(),
            Some(code),
            "{refused:?}"
        );
        assert!(
            format!("{refused:?}").contains("stopped answering"),
            "{refused:?}"
        );
        let kept = machine.scratch.path().join("share/lemonfiber/backups");
        assert_eq!(
            std::fs::read_dir(kept).into_iter().flatten().count(),
            0,
            "after {answers}"
        );
    }
}

#[tokio::test]
async fn what_a_restore_put_aside_beside_a_service_is_in_no_backup() {
    let machine = Machine::laid_out("kept-aside", false);
    for aside in [
        "sonarr.kept-7",
        "sonarr.replaced",
        "sonarr.discarded-7",
        "sonarr.restoring",
    ] {
        write(
            &machine.project.join("config").join(aside).join("db"),
            "old",
        );
    }

    let report = machine.taken(None).await;

    let held: Vec<String> = entries(&report.path)
        .into_iter()
        .map(|(name, _, _)| name)
        .filter(|name| name.contains("sonarr."))
        .collect();
    assert_eq!(held, Vec::<String>::new());
}

#[tokio::test]
async fn where_the_engine_does_not_answer_the_refusal_says_where_the_files_are() {
    let mut machine = Machine::laid_out("kept-unanswered", false);
    machine.ctx.seams.engine =
        std::sync::Arc::new(lemonfiber_fixtures::support::Reporting::absent());

    let refused = backup(&machine.ctx, None).await.err();

    let said = format!("{refused:?}");
    assert_eq!(
        refused.map(|problem| problem.code.to_string()).as_deref(),
        Some("BACKUP-4")
    );
    for part in ["config", "mounts"] {
        let part = machine.project.join(part).display().to_string();
        assert!(said.contains(&part), "{part}: {said}");
    }
    assert!(said.contains("Start Docker first"), "{said}");
}

#[tokio::test]
async fn a_restore_gives_each_file_back_to_whom_the_backup_says() {
    for service in [Some("sonarr"), None] {
        let machine = Machine::laid_out(&format!("back-owners-{}", service.is_some()), false);
        let database = machine.project.join("mounts/sonarr/state/sonarr.db");
        write(&database, "rows");
        machine.engine.give(&database, (911, 1911, 0o640));
        let program = machine.project.join("config/sonarr/helper");
        write(&program, "a program");
        machine.engine.give(&program, (0, 0, 0o4755));
        let report = machine.taken(service).await;
        write(&database, "changed since");
        machine.engine.give(&database, (1, 1, 0o600));
        write(
            &machine.project.join("config/sonarr/since.txt"),
            "made since",
        );

        let done = machine.put_back(&report.path).await;

        assert_eq!(
            std::fs::read_to_string(&database).ok().as_deref(),
            Some("rows"),
            "{service:?}"
        );
        assert_eq!(machine.engine.owner(&database), (911, 1911, 0o640));
        assert_eq!(machine.engine.owner(&program), (0, 0, 0o755));
        assert!(!machine.project.join("config/sonarr/since.txt").exists());
        let raised: Vec<String> = done
            .raised
            .iter()
            .flat_map(|one| &one.paths)
            .map(|path| path.display().to_string())
            .collect();
        assert_eq!(raised, ["services/sonarr/helper"], "{service:?}");
        assert_eq!(done.undeleted, Vec::<std::path::PathBuf>::new());
        assert_eq!(machine.aside(), Vec::<String>::new(), "{service:?}");
    }
}

#[tokio::test]
async fn what_a_restore_that_was_cut_off_had_replaced_is_kept_and_named_with_its_size() {
    let machine = Machine::laid_out("back-kept", false);
    let report = machine.taken(Some("sonarr")).await;
    let replaced = machine.project.join("config/sonarr.replaced/sonarr.db");
    write(&replaced, "the only one");

    let done = machine.put_back(&report.path).await;

    let sizes: Vec<Option<u64>> = done.earlier.iter().map(|one| one.bytes).collect();
    assert_eq!(sizes, [Some(12)]);
    for one in done.earlier {
        let kept = std::fs::read_to_string(one.at.join("sonarr.db"));
        assert_eq!(kept.ok().as_deref(), Some("the only one"));
    }
}

/// An engine that gives files to somebody else than it is told refuses the restore while the
/// old files are still in place.
#[tokio::test]
async fn files_that_come_back_as_somebody_elses_replace_nothing() {
    let machine = Machine::laid_out("back-mapped", false);
    let report = machine.taken(None).await;
    write(
        &machine.project.join("config/sonarr/config.xml"),
        "changed since",
    );
    let mapping = lemonfiber_fixtures::handing::Handing::mapping_all_to(501);
    let mut machine = machine;
    machine.ctx.seams.trees = mapping;

    let refused = machine.asked_back(&report.path).await.err();

    assert_eq!(
        refused
            .as_ref()
            .map(|problem| problem.code.to_string())
            .as_deref(),
        Some("CONFIG-2")
    );
    let said = format!("{refused:?}");
    assert!(said.contains("1000:1000") && said.contains("501"), "{said}");
    assert_eq!(
        machine.read("config/sonarr/config.xml").as_deref(),
        Some("changed since")
    );
    assert_eq!(machine.aside(), Vec::<String>::new());
}

/// Every command the refusal of an older format names is run as it stands, and gives the files
/// back.
#[cfg(unix)]
#[tokio::test]
async fn an_archive_of_an_older_format_is_refused_with_a_way_that_gives_its_files_back() {
    let machine = Machine::laid_out("back-older", false);
    let backups = machine.scratch.path().join("share/lemonfiber/backups");
    assert!(std::fs::create_dir_all(&backups).is_ok());
    let archive = backups.join("lemonfiber-full-1.tar.gz");
    let manifest = serde_json::json!({
        "schema": 2, "product_version": "0.19.2", "created_at": 1,
        "data_root": "", "scope": { "scope": "whole_stack" },
        "sensitive": true, "members": [],
    });
    let held = [
        ("manifest.json", manifest.to_string()),
        ("config/.env", "PUID=1\n".to_owned()),
        ("services/sonarr/config.xml", "older".to_owned()),
        ("stack/mounts/caddy/site/Caddyfile", "older".to_owned()),
    ];
    let Ok(file) = std::fs::File::create(&archive) else {
        unreachable!("the archive is written beneath the machine")
    };
    let packing = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
    let mut packed = tar::Builder::new(packing);
    for (name, text) in &held {
        let mut header = tar::Header::new_gnu();
        header.set_size(u64::try_from(text.len()).unwrap_or_default());
        header.set_mode(0o600);
        assert!(packed
            .append_data(&mut header, name, text.as_bytes())
            .is_ok());
    }
    let written = packed
        .into_inner()
        .and_then(flate2::write::GzEncoder::finish);
    assert!(written.is_ok());

    let refused = machine.asked_back(&archive).await.err();
    let Some(refused) = refused else {
        unreachable!("a format this build cannot read is refused")
    };

    assert_eq!(refused.code.to_string(), "RESTORE-3");
    let commands: Vec<String> = refused
        .remedies
        .iter()
        .filter_map(|way| way.detail.clone())
        .collect();
    assert_eq!(commands.len(), 4, "{commands:?}");
    for command in commands {
        let ran = std::process::Command::new("sh")
            .args(["-c", &command])
            .status();
        assert!(ran.is_ok_and(|ran| ran.success()), "{command}");
    }
    assert_eq!(
        machine.read("config/sonarr/config.xml").as_deref(),
        Some("older")
    );
    assert_eq!(
        machine.read("mounts/caddy/site/Caddyfile").as_deref(),
        Some("older")
    );
    let settings = machine.scratch.path().join("cfg/lemonfiber/.env");
    assert_eq!(
        std::fs::read_to_string(settings).ok().as_deref(),
        Some("PUID=1\n")
    );
}
