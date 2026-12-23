use std::path::{Path, PathBuf};

use lemonfiber_fixtures::foreign::Foreign;

use crate::app::Ctx;
use crate::error::codes::life::MOUNT_UNOWNED;
use crate::error::codes::stack::STACK_NOT_WRITTEN;
use crate::journal::Kind;
use crate::project::FILE;
use crate::test_support::Holds as _;

use super::super::linking::unlinked;

const PROJECT: &str = "services:\n  shelf:\n    volumes:\n      - library:/data\n      - ./config/shelf:/config\n      - ./mounts/shelf/cache:/cache:ro\n  reader:\n    volumes:\n      - ./config/reader:/config\n";

/// A machine whose project directory holds the project and none of its mount sources;
/// answers where the project directory is.
fn machine(name: &str) -> (Ctx, PathBuf) {
    let mut ctx = crate::test_support::a_context()
        .over(crate::test_support::embedded())
        .build();
    let env = crate::test_support::env_without_password(name);
    let project = env.with_file_name("stack");
    ctx.settings.stack_dir = Some(project.clone());
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx = ctx.holding(env);
    let _ = std::fs::remove_dir_all(&project);
    let _ = std::fs::create_dir_all(&project);
    let _ = std::fs::write(project.join(FILE), PROJECT);
    (ctx, project)
}

/// Both services of [`PROJECT`], as a start of the whole of it addresses them.
fn both() -> Vec<String> {
    vec!["shelf".to_owned(), "reader".to_owned()]
}

/// Every directory the journal holds as made, in the order it holds them.
fn made(ctx: &Ctx) -> Vec<String> {
    crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .map(|journal| journal.changes().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|change| match change.kind {
            Kind::Made { path } => Some(path),
            _ => None,
        })
        .collect()
}

/// The path `relative`, written with `/`, names beneath `project`, as the journal names it.
fn shown(project: &Path, relative: &str) -> String {
    relative
        .split('/')
        .fold(project.to_path_buf(), |path, part| path.join(part))
        .display()
        .to_string()
}

#[test]
fn each_source_not_there_is_made_before_a_start_and_journalled_parent_first() {
    let (ctx, project) = machine("sourcing-made");

    assert!(unlinked(&ctx, &both()).is_ok());

    let sources = ["config/shelf", "mounts/shelf/cache", "config/reader"];
    for source in sources {
        assert!(project.join(source).is_dir(), "{source}");
    }
    assert_eq!(
        made(&ctx),
        [
            "config",
            "config/shelf",
            "mounts",
            "mounts/shelf",
            "mounts/shelf/cache",
            "config/reader"
        ]
        .map(|one| shown(&project, one))
    );
    assert!(unlinked(&ctx, &both()).is_ok());
    assert_eq!(made(&ctx).len(), 6, "nothing is made twice");
}

#[cfg(unix)]
#[test]
fn each_directory_made_is_the_user_lemonfiber_runs_as() {
    use std::os::unix::fs::MetadataExt as _;
    let (ctx, project) = machine("sourcing-owned");
    let ours = std::fs::metadata(&project).map(|found| found.uid()).ok();

    assert!(unlinked(&ctx, &both()).is_ok());

    for made in [
        "config",
        "config/shelf",
        "mounts",
        "mounts/shelf",
        "mounts/shelf/cache",
    ] {
        assert_eq!(
            std::fs::metadata(project.join(made))
                .map(|found| found.uid())
                .ok(),
            ours,
            "{made}"
        );
    }
}

#[test]
fn a_start_makes_only_the_sources_of_the_services_it_starts() {
    let (ctx, project) = machine("sourcing-addressed");

    assert!(unlinked(&ctx, &["reader".to_owned()]).is_ok());

    assert!(project.join("config/reader").is_dir());
    assert!(!project.join("config/shelf").exists());
    assert!(!project.join("mounts").exists());
    assert_eq!(
        made(&ctx),
        ["config", "config/reader"].map(|one| shown(&project, one))
    );
}

#[test]
fn a_source_that_is_there_is_left_as_it_stands() {
    let (ctx, project) = machine("sourcing-kept");
    let kept = project.join("config/shelf/settings.xml");
    let _ = std::fs::create_dir_all(project.join("config/shelf"));
    let _ = std::fs::write(&kept, "kept");

    assert!(unlinked(&ctx, &both()).is_ok());

    assert_eq!(std::fs::read_to_string(&kept).ok().as_deref(), Some("kept"));
    let made = made(&ctx);
    assert!(!made.contains(&shown(&project, "config")), "{made:?}");
    assert!(!made.contains(&shown(&project, "config/shelf")), "{made:?}");
}

#[test]
fn a_rehearsal_makes_nothing() {
    let (mut ctx, project) = machine("sourcing-rehearsed");
    ctx.dry_run = true;

    assert!(unlinked(&ctx, &both()).is_ok());

    assert!(!project.join("config").exists());
    assert!(made(&ctx).is_empty());
}

#[test]
fn nothing_is_made_where_it_cannot_be_journalled() {
    let (ctx, project) = machine("sourcing-unjournalled");
    let journal = crate::app::targets::layout(&ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    let _ = std::fs::remove_file(&journal);
    let _ = std::fs::create_dir_all(&journal);

    assert!(unlinked(&ctx, &both()).is_err());

    assert!(!project.join("config/shelf").exists());
}

#[test]
fn a_directory_of_the_stacks_own_that_is_another_users_refuses_the_start_naming_it() {
    let (mut ctx, project) = machine("sourcing-unowned");
    let held = project.join("mounts");
    let _ = std::fs::create_dir_all(&held);
    ctx.seams.confined = Foreign::holding(ctx.seams.confined.clone(), held.clone());

    let refused = unlinked(&ctx, &both()).err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(MOUNT_UNOWNED)
    );
    let said = refused
        .as_ref()
        .map(|problem| problem.summary.clone())
        .unwrap_or_default();
    assert_eq!(
        said,
        format!(
            "shelf was not started: {} is another user's",
            held.display()
        )
    );
    let remedy = refused
        .and_then(|problem| problem.remedies.first().map(|one| one.action.clone()))
        .unwrap_or_default();
    assert!(
        remedy.starts_with(&format!("Hand {} back", held.display())),
        "{remedy}"
    );
    assert!(!project.join("config").exists(), "nothing is made");
    assert!(made(&ctx).is_empty());
}

#[test]
fn a_source_another_user_owns_is_no_refusal() {
    let (mut ctx, project) = machine("sourcing-leaf");
    let leaf = project.join("config/shelf");
    let _ = std::fs::create_dir_all(&leaf);
    ctx.seams.confined = Foreign::holding(ctx.seams.confined.clone(), leaf);

    assert!(unlinked(&ctx, &both()).is_ok());

    assert!(project.join("mounts/shelf/cache").is_dir());
}

#[test]
fn a_source_that_cannot_be_made_refuses_the_start_with_the_platforms_reason() {
    let (mut ctx, project) = machine("sourcing-unmade");
    let source = project.join("config/shelf");
    ctx.seams.confined = Foreign::holding(ctx.seams.confined.clone(), source.clone());

    let refused = unlinked(&ctx, &both()).err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(STACK_NOT_WRITTEN)
    );
    assert_eq!(
        refused.as_ref().map(|problem| problem.summary.clone()),
        Some(format!(
            "The stack could not be written to {}",
            source.display()
        ))
    );
    assert_eq!(
        refused.and_then(|problem| problem.detail),
        Some("it is somebody else's".to_owned())
    );
    assert!(!source.exists());
}
