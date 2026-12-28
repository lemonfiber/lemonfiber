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
