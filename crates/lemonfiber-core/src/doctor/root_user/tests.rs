use super::{RootUserCheck, CHECK};
use crate::doctor::{Category, Check as _, Verdict};
use crate::error::codes::config::SERVICES_AS_ROOT;
use crate::test_support::Holds as _;

/// What the check finds of settings holding `text`.
async fn found(name: &str, text: &str) -> Option<Verdict> {
    let env = crate::test_support::env_without_password(name);
    assert!(std::fs::write(&env, text).is_ok());
    let mut ctx = crate::test_support::a_context().build();
    ctx.settings.env_file = Some(env.to_path_buf());
    let ctx = ctx.holding(env);
    let check = RootUserCheck::of(&ctx);
    assert_eq!(check.category(), Category::Config);
    assert_eq!(check.reports().map(|one| one.check).as_deref(), Some(CHECK));
    check.run().await.into_iter().next().map(|one| one.verdict)
}

#[tokio::test]
async fn a_zero_put_in_the_settings_by_hand_is_named_with_what_to_give() {
    for (name, text, named) in [
        ("root-user", "PUID=0\nPGID=1000\n", ": PUID"),
        ("root-group", "PUID=1000\nPGID=0\n", ": PGID"),
        ("root-both", "PUID=0\nPGID=0\n", ": PUID, PGID"),
    ] {
        let verdict = found(name, text).await;

        let Some(Verdict::Fail(problem)) = verdict else {
            unreachable!("root in the settings is a failure, not {verdict:?}");
        };
        assert_eq!(problem.code, SERVICES_AS_ROOT);
        assert!(problem.summary.ends_with(named), "{problem:?}");
        assert!(problem
            .detail
            .is_some_and(|said| said.contains("ordinary user and group")));
    }
}

#[tokio::test]
async fn an_ordinary_user_or_none_named_passes() {
    for (name, text) in [("ordinary-user", "PUID=1000\nPGID=1000\n"), ("no-user", "")] {
        assert!(matches!(
            found(name, text).await,
            Some(Verdict::Pass { .. })
        ));
    }
}
