use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use lemonfiber_platform::fs::{Left, Owned};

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

/// `found` as the search answers it: where, whose, and whether it is given back whole.
fn found(named: &[(&str, u32, bool)]) -> BTreeMap<PathBuf, Left> {
    named
        .iter()
        .map(|(at, uid, whole)| {
            let at = PathBuf::from(at);
            let left = Left {
                at: at.clone(),
                to: somebody(*uid),
                whole: *whole,
                another: false,
            };
            (at, left)
        })
        .collect()
}

/// Every command `said` gives.
fn typed(said: &Verdict) -> Vec<String> {
    let Verdict::Fail(problem) = said else {
        unreachable!("a file of root's is a failure, not {said:?}");
    };
    assert_eq!(problem.code, LEFT_BY_ROOT);
    let remedies = problem.remedies.iter();
    remedies.filter_map(|one| one.detail.clone()).collect()
}

#[test]
fn what_is_roots_is_named_with_the_command_that_gives_each_back_to_its_own() {
    let said = verdict(
        &found(&[
            ("/home/a/.env", 1000, false),
            ("/home/a/it's", 1000, false),
            ("/home/a/one", 1000, true),
            ("/srv/stack/file", 1002, false),
        ]),
        &BTreeSet::new(),
    );

    assert!(matches!(&said, Verdict::Fail(problem) if problem
        .summary
        .contains("/home/a/.env, /home/a/it's, /home/a/one, /srv/stack/file")));
    assert_eq!(
        typed(&said),
        [
            "sudo chown -h 1000:1000 /home/a/.env \"/home/a/it's\"\n\
             sudo chown -hR 1000:1000 /home/a/one",
            "sudo chown -h 1002:1002 /srv/stack/file",
            "lemonfiber doctor",
        ]
    );
}

/// A file another name leads to is named with the rest and stands in no command.
#[test]
fn a_file_another_name_leads_to_is_named_and_given_no_command() {
    let mut found = found(&[
        ("/home/a/.env", 1000, false),
        ("/home/a/profile", 1000, false),
    ]);
    if let Some(second) = found.get_mut(std::path::Path::new("/home/a/profile")) {
        second.another = true;
    }

    let said = verdict(&found, &BTreeSet::new());

    let typed = typed(&said);
    assert_eq!(
        typed.first().map(String::as_str),
        Some("sudo chown -h 1000:1000 /home/a/.env")
    );
    assert!(
        typed.iter().all(|one| !one.contains("profile")),
        "{typed:?}"
    );
    assert!(matches!(&said, Verdict::Fail(problem) if problem
        .remedies
        .iter()
        .any(|one| one.action.contains("Another name leads") && one.action.contains("/home/a/profile"))));
}

/// Root for a directory nobody may write in, nobody known for a link, and somebody else for
/// the rest.
#[cfg(unix)]
fn closed_are_roots(meta: &std::fs::Metadata) -> Option<Owned> {
    let root = meta.is_dir() && meta.permissions().readonly();
    (!meta.is_symlink()).then(|| somebody(if root { 0 } else { 1000 }))
}

/// A stack directory of root's is given back without what the services keep in it, which no
/// command names or goes through.
#[cfg(unix)]
#[tokio::test]
async fn a_stack_of_roots_is_given_back_without_the_services_files() {
    let env = crate::test_support::env_without_password("left-by-root-stack");
    let stack = env.with_file_name("stack");
    let service = stack.join("config").join("player");
    assert!(std::fs::create_dir_all(&service).is_ok());
    assert!(std::fs::write(service.join("library"), "a service's").is_ok());
    let closed = |now: bool| {
        std::fs::metadata(&stack).is_ok_and(|meta| {
            let mut permissions = meta.permissions();
            permissions.set_readonly(now);
            std::fs::set_permissions(&stack, permissions).is_ok()
        })
    };
    assert!(closed(true));
    let mut ctx = crate::test_support::a_context().build();
    ctx.settings.stack_dir = Some(stack.clone());
    ctx.settings.env_file = Some(env.to_path_buf());
    let ctx = ctx.holding(env);
    let check = LeftByRootCheck {
        whose: closed_are_roots,
        ..LeftByRootCheck::of(&ctx)
    };

    let said = check.run().await.into_iter().next().map(|one| one.verdict);

    assert!(closed(false));
    let typed = said.as_ref().map(typed).unwrap_or_default();
    let real = std::fs::canonicalize(&stack).unwrap_or_default();
    let alone = format!("sudo chown -h 1000:1000 {}", real.display());
    assert_eq!(typed.first(), Some(&alone));
    assert!(typed.iter().all(|one| !one.contains("-hR")), "{typed:?}");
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

#[test]
fn what_could_not_be_looked_into_is_never_a_pass() {
    let closed = BTreeSet::from([PathBuf::from("/home/a/closed")]);

    let alone = verdict(&BTreeMap::new(), &closed);
    let beside = verdict(&found(&[("/home/a/.env", 1000, false)]), &closed);

    assert!(
        matches!(&alone, Verdict::Unverified { reason, .. } if reason.contains("/home/a/closed")),
        "{alone:?}"
    );
    assert!(
        matches!(&beside, Verdict::Fail(problem) if problem
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains("/home/a/closed"))),
        "{beside:?}"
    );
}
