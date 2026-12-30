use super::{UntriedCheck, CHECK};
use crate::app::Ctx;
use crate::doctor::{Category, Check, Verdict};
use crate::error::codes::restore::PASSWORDS_UNTOLD;
use crate::plugin::Installed;
use crate::test_support::{a_context, env_at, media};

/// What the check finds on a machine named `name` with `installed` as its media server.
async fn found(name: &str, installed: Option<Installed>) -> Option<Verdict> {
    let env_file = env_at(name, "a-password");
    let ctx: Ctx = a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(env_file.with_file_name("data").join("stack")),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build();
    if let Some(installed) = installed {
        media::MOVED.moved_in_as(&ctx, installed);
    }
    let check = UntriedCheck::new(ctx);
    assert_eq!(check.category(), Category::Services);
    assert_eq!(check.reports().map(|one| one.check), Some(CHECK.to_owned()));
    let mut findings = check.run().await;
    assert_eq!(findings.len(), 1);
    findings.pop().map(|one| one.verdict)
}

/// The plugin is named with what a restore would do, and with what updates it.
#[tokio::test]
async fn a_plugin_that_cannot_tell_who_has_a_password_is_warned_of() {
    let Some(Verdict::Warn(problem)) = found("untried-unstated", media::speaking(1)).await else {
        unreachable!("a restore would switch everybody off")
    };
    assert_eq!(problem.code, PASSWORDS_UNTOLD);
    assert!(problem.summary.contains("The jellyfin plugin cannot tell"));
    assert!(problem.summary.contains("is switched off"));
    let mut ways = problem.remedies.iter();
    assert!(
        ways.any(|one| one.detail.as_deref() == Some("lemonfiber plugin update jellyfin jellyfin"))
    );
}

#[tokio::test]
async fn a_plugin_that_can_tell_passes_and_without_one_nothing_is_looked_at() {
    let offered = found("untried-stated", media::speaking(2)).await;
    assert!(matches!(offered, Some(Verdict::Pass { .. })));
    let none = found("untried-none", None).await;
    assert!(matches!(none, Some(Verdict::Skipped { .. })));
}
