use lemonfiber_fixtures::scratch::Scratch;

use super::{CHECK, OutsideContractCheck};
use crate::app::Ctx;
use crate::app::plugins::conformance::witness;
use crate::doctor::{Category, Check, Finding, Verdict};

/// A context whose records are kept in a directory of the test's own.
fn keeping(tag: &str) -> Ctx {
    let dir = Scratch::new(&format!("outside-contract-{tag}"));
    let env = dir.join(".env");
    let mut ctx = crate::test_support::a_context().holding(dir).build();
    ctx.settings.env_file = Some(env);
    ctx
}

/// What the check finds over `ctx`, each filed under its one name.
async fn found(ctx: &Ctx) -> Vec<Finding> {
    let check = OutsideContractCheck::new(ctx.clone());
    assert_eq!(check.category(), Category::Services);
    let findings = check.run().await;
    assert!(findings.iter().all(|one| one.check == CHECK));
    findings
}

#[tokio::test]
async fn nothing_kept_passes() {
    let findings = found(&keeping("nothing")).await;

    assert!(
        matches!(findings.as_slice(), [one] if matches!(one.verdict, Verdict::Pass { .. })),
        "{findings:?}"
    );
}

/// **Each plugin asked nothing of a capability is named, with why, since when and the
/// command that lets it answer again.**
#[tokio::test]
async fn each_answer_kept_fails_naming_the_plugin_why_since_when_and_the_command() {
    let ctx = keeping("kept");
    witness(&ctx, "plex", "media.serve", None).nonconforming("playing", "the answer did not read");
    witness(&ctx, "emby", "identity.source", None)
        .nonconforming("household", "418 is not declared");

    let findings = found(&ctx).await;

    assert_eq!(findings.len(), 2, "{findings:?}");
    let since = ctx.stamp().said();
    for (plugin, capability, operation, why) in [
        ("plex", "media.serve", "playing", "the answer did not read"),
        (
            "emby",
            "identity.source",
            "household",
            "418 is not declared",
        ),
    ] {
        let command = format!("lemonfiber plugin prove {plugin}");
        assert!(
            findings.iter().any(|one| {
                let said = format!("{one:?}");
                matches!(one.verdict, Verdict::Fail(_))
                    && [plugin, capability, operation, why, &command, &since]
                        .iter()
                        .all(|part| said.contains(*part))
            }),
            "{plugin}: {findings:?}"
        );
    }
}

/// A record that cannot be read shuts every plugin out, so it fails rather than passes.
#[tokio::test]
async fn a_record_that_cannot_be_read_fails() {
    let ctx = keeping("unread");
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::NONCONFORMING);
    assert!(at.is_some_and(|at| std::fs::write(at, "not a record").is_ok()));

    let findings = found(&ctx).await;

    assert!(
        matches!(findings.as_slice(), [one] if matches!(one.verdict, Verdict::Fail(_))),
        "{findings:?}"
    );
}
