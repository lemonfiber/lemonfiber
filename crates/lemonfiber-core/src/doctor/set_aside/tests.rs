use lemonfiber_fixtures::support::a_password;

use super::{CHECK, SetAsideCheck};
use crate::app::Ctx;
use crate::doctor::{Category, Check, Verdict};
use crate::error::codes::restore::SET_ASIDE_KEPT;
use crate::test_support::{a_context, env_at};

/// A machine of its own, and where it keeps earlier versions of plugins.
fn machine(name: &str) -> (Ctx, std::path::PathBuf) {
    let env = env_at(name, &a_password());
    let ctx = a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            stack_dir: Some(env.with_file_name("data").join("stack")),
            ..crate::config::Settings::default()
        })
        .holding(env)
        .build();
    let at = crate::app::targets::layout(&ctx)
        .map(|paths| paths.earlier())
        .unwrap_or_default();
    (ctx, at)
}

/// What the check finds on the machine `ctx` is.
async fn found(ctx: &Ctx) -> Option<Verdict> {
    let check = SetAsideCheck::new(ctx.clone());
    assert_eq!(check.category(), Category::Storage);
    assert_eq!(check.reports().map(|one| one.check), Some(CHECK.to_owned()));
    let mut findings = check.run().await;
    assert_eq!(findings.len(), 1);
    findings.pop().map(|one| one.verdict)
}

/// Each directory is named with its path for as long as it is there, and no version kept for
/// an undo is.
#[tokio::test]
async fn what_a_restore_moved_out_of_the_way_is_warned_of_until_it_is_gone() {
    let (ctx, at) = machine("set-aside");
    assert!(matches!(found(&ctx).await, Some(Verdict::Pass { .. })));

    let left = ["kiosk.left-1", "seerr.left-2"].map(|name| at.join(name));
    for one in left.iter().chain([&at.join("navidrome")]) {
        assert!(std::fs::create_dir_all(one).is_ok());
    }

    let verdict = found(&ctx).await;
    let Some(Verdict::Warn(problem)) = verdict else {
        unreachable!("what is left is a warning, not {verdict:?}");
    };
    assert_eq!(problem.code, SET_ASIDE_KEPT);
    assert!(problem.summary.ends_with("kiosk, seerr"), "{problem:?}");
    let said: Vec<&str> = problem
        .remedies
        .iter()
        .map(|one| one.action.as_str())
        .collect();
    for one in &left {
        let named = one.display().to_string();
        assert!(said.iter().any(|said| said.contains(&named)), "{said:?}");
        assert!(std::fs::remove_dir_all(one).is_ok());
    }
    assert!(matches!(found(&ctx).await, Some(Verdict::Pass { .. })));
}

/// Files of a service that were put aside are named with where they are until they are gone.
#[tokio::test]
async fn files_put_aside_are_warned_of_until_they_are_gone() {
    let (ctx, _) = machine("set-aside-files");
    let stack = crate::app::project::directory(&ctx).unwrap_or_default();
    let put = stack.join("mounts/kiosk.kept-5");
    assert!(std::fs::create_dir_all(put.join("library")).is_ok());

    let verdict = found(&ctx).await;

    let Some(Verdict::Warn(problem)) = verdict else {
        unreachable!("what was put aside is a warning, not {verdict:?}");
    };
    assert!(problem.summary.ends_with("kiosk"), "{problem:?}");
    let named = put.display().to_string();
    let mut said = problem.remedies.iter();
    assert!(said.any(|one| one.action.contains(&named)), "{problem:?}");
    assert!(std::fs::remove_dir_all(put).is_ok());
    assert!(matches!(found(&ctx).await, Some(Verdict::Pass { .. })));
}

#[tokio::test]
async fn a_directory_that_cannot_be_read_leaves_it_unverified() {
    let (ctx, at) = machine("set-aside-unread");
    assert!(crate::config::store::write(&at, "in the way").is_ok());

    let verdict = found(&ctx).await;

    assert!(
        matches!(verdict, Some(Verdict::Unverified { .. })),
        "{verdict:?}"
    );
}
