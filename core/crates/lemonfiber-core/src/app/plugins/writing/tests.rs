//! Writing what an install lands: the record of each path it brings into being, and a
//! write the machine refuses.

use std::path::PathBuf;

use lemonfiber_fixtures::ports::STAMPED;

use super::{carry_out, missing_from};
use crate::app::Ctx;
use crate::plugin::{Lands, Write};
use crate::test_support::Holds as _;

/// A machine whose configuration and stack directories are both known; answers where its
/// journal is.
fn machine(name: &str) -> (Ctx, PathBuf) {
    let mut ctx = crate::test_support::a_context().build();
    let env = crate::test_support::env_without_password(name);
    ctx.settings.stack_dir = Some(env.with_file_name("data").join("stack"));
    ctx.settings.env_file = Some(env.to_path_buf());
    ctx = ctx.holding(env);
    let journal = crate::app::targets::layout(&ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    (ctx, journal)
}

#[test]
fn every_missing_directory_above_a_file_is_recorded_and_a_file_already_there_is_not() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("missing-from");
    let file = dir.join("a").join("b").join("kept.env");

    assert_eq!(
        missing_from(&file, false),
        vec![dir.join("a"), dir.join("a").join("b"), file.clone()]
    );
    assert_eq!(
        missing_from(&dir.join("x").join("y"), true),
        vec![dir.join("x"), dir.join("x").join("y")]
    );
    let _ = std::fs::create_dir_all(dir.join("a").join("b"));
    let _ = std::fs::write(&file, "held");
    assert!(missing_from(&file, false).is_empty());
}

#[test]
fn a_project_whose_journal_cannot_be_written_is_not_written() {
    let (ctx, journal) = machine("unjournalled-document");
    let _ = std::fs::create_dir_all(&journal);
    let project = ctx
        .settings
        .stack_dir
        .clone()
        .unwrap_or_default()
        .join(crate::project::FILE);

    let written = carry_out(
        &ctx,
        "tools",
        STAMPED,
        &[Write {
            path: project.clone(),
            lands: Lands::Document {
                previous: None,
                text: "name: lemonfiber\n".to_owned(),
            },
        }],
    );

    assert!(written.is_err());
    assert!(!project.exists());
}

#[test]
fn a_secrets_file_that_cannot_be_written_is_refused_naming_it() {
    let (ctx, journal) = machine("unwritten-secrets");
    let blocked = journal.with_file_name("blocked");
    let _ = std::fs::write(&blocked, "a file, not a directory");
    let path = blocked.join("tools.env");

    let refused = carry_out(
        &ctx,
        "tools",
        STAMPED,
        &[Write {
            path: path.clone(),
            lands: Lands::Secrets(Vec::new()),
        }],
    )
    .err();

    assert!(
        refused.is_some_and(|problem| problem.summary.contains(&path.display().to_string())),
        "named"
    );
}

/// An adapter's container can write its own configuration directory, so a link it plants
/// on the way to where its key is written leads the write nowhere outside.
#[cfg(unix)]
#[test]
fn a_key_whose_directory_is_a_planted_link_is_refused_and_nothing_lands_outside() {
    let (ctx, _) = machine("keyed-linked");
    let stack = ctx.settings.stack_dir.clone().unwrap_or_default();
    let outside = stack.with_file_name("outside");
    let _ = std::fs::create_dir_all(stack.join("config"));
    let _ = std::fs::create_dir_all(&outside);
    let _ = std::os::unix::fs::symlink(&outside, stack.join("config").join("adapter"));
    let key = stack.join("config").join("adapter").join("api.key");

    let refused = carry_out(
        &ctx,
        "tools",
        STAMPED,
        &[Write {
            path: key,
            lands: Lands::Key,
        }],
    );

    assert!(refused.is_err());
    assert_eq!(
        std::fs::read_dir(&outside).map(Iterator::count).ok(),
        Some(0)
    );
}

/// What is written for an adapter of a stack directory root owns goes to the fallback
/// user, and a hand-over the machine refuses stops the install naming the path.
#[cfg(unix)]
#[test]
fn a_hand_over_the_machine_refuses_names_what_was_not_handed_over() {
    use std::os::unix::fs::MetadataExt as _;
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named("writing-handed");
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(std::fs::create_dir_all(&dir).is_ok());
    let key = dir.join("lemonfiber.key");
    assert!(std::fs::write(&key, "key").is_ok());
    let runner = std::fs::metadata(&key).map(|held| held.uid()).ok();

    let handed = super::handed_over(&key, std::path::Path::new("/"));

    if matches!(runner, Some(0 | 1000)) {
        assert!(handed.is_ok(), "{handed:?}");
    } else {
        assert!(
            handed.as_ref().is_err_and(|problem| problem
                .summary
                .contains(&key.display().to_string())
                && problem
                    .detail
                    .as_deref()
                    .is_some_and(|why| why.contains("1000:1000"))),
            "{handed:?}"
        );
    }
}
