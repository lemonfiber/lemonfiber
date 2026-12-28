use std::collections::BTreeMap;
use std::path::PathBuf;

use lemonfiber_platform::fs::Owned;

use super::{verdict, LeftByRootCheck, CHECK};
use crate::doctor::{Category, Check as _, Verdict};
use crate::error::codes::config::LEFT_BY_ROOT;
use crate::test_support::Holds as _;

/// Somebody's user and group.
fn somebody(uid: u32) -> Owned {
    Owned {
        uid,
        gid: uid,
        mode: 0o600,
    }
}

#[test]
fn what_is_roots_is_named_with_the_command_that_gives_each_back_to_its_own() {
    let found = BTreeMap::from([
        (PathBuf::from("/home/a/.env"), somebody(1000)),
        (PathBuf::from("/home/a/it's"), somebody(1000)),
        (PathBuf::from("/srv/stack/file"), somebody(1002)),
    ]);

    let said = verdict(found);

    let Verdict::Fail(problem) = said else {
        unreachable!("a file of root's is a failure, not {said:?}");
    };
    assert_eq!(problem.code, LEFT_BY_ROOT);
    assert!(problem
        .summary
        .contains("/home/a/.env, /home/a/it's, /srv/stack/file"));
    let typed: Vec<&str> = problem
        .remedies
        .iter()
        .filter_map(|one| one.detail.as_deref())
        .collect();
    assert_eq!(typed.len(), 2, "{typed:?}");
    assert!(typed
        .first()
        .is_some_and(|one| one.starts_with("sudo chown -hR 1000:1000 '/home/a/.env' ")));
    assert_eq!(
        typed.get(1).copied(),
        Some("sudo chown -hR 1002:1002 '/srv/stack/file'")
    );
}

#[tokio::test]
async fn nothing_is_said_where_nothing_is_roots() {
    let env = crate::test_support::env_without_password("left-by-root");
    let mut ctx = crate::test_support::a_context().build();
    ctx.settings.stack_dir = Some(env.with_file_name("stack"));
    ctx.settings.env_file = Some(env.to_path_buf());
    let ctx = ctx.holding(env);
    let check = LeftByRootCheck::of(&ctx);

    let found = check.run().await;

    assert_eq!(check.category(), Category::Config);
    assert_eq!(check.apart.len(), 2);
    assert!(!check.own.is_empty());
    assert_eq!(check.reports().map(|one| one.check).as_deref(), Some(CHECK));
    assert!(found
        .iter()
        .all(|one| matches!(one.verdict, Verdict::Pass { .. })));
    assert_eq!(found.len(), 1);
}
