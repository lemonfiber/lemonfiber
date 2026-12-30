use lemonfiber_fixtures::scratch::Scratch;

use super::{UnstatedCheck, CHECK};
use crate::app::Ctx;
use crate::doctor::{Category, Check, Finding, Verdict};
use crate::plugin::{Placed, Register};
use crate::test_support::{a_placed, an_installed};

/// A machine whose record holds one plugin, whose service `placing` readies.
fn holding(tag: &str, placing: impl Fn(&mut Placed)) -> Ctx {
    let dir = Scratch::new(&format!("unstated-{tag}"));
    let env = dir.join(".env");
    let mut ctx = crate::test_support::a_context().holding(dir).build();
    ctx.settings.env_file = Some(env);
    let mut placed = a_placed("plex-adapter", &["media.serve"], Some(8080));
    placing(&mut placed);
    let mut register = Register::empty();
    assert!(register.record(an_installed("plex", vec![placed])).is_ok());
    let kept = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    ctx
}

/// What the check finds over `ctx`, each filed under its one name.
async fn found(ctx: &Ctx) -> Vec<Finding> {
    let check = UnstatedCheck::new(ctx.clone());
    assert_eq!(check.category(), Category::Services);
    let findings = check.run().await;
    assert!(findings.iter().all(|one| one.check == CHECK));
    findings
}

#[tokio::test]
async fn a_plugin_that_states_what_it_offers_or_speaks_nothing_passes() {
    let stating = holding("stated", |placed| {
        crate::test_support::adapted::restated(placed, vec!["media.serve@1".to_owned()]);
    });
    let silent = holding("speechless", |_| {});
    for ctx in [stating, silent] {
        let findings = found(&ctx).await;
        assert!(
            matches!(findings.as_slice(), [one] if matches!(one.verdict, Verdict::Pass { .. })),
            "{findings:?}"
        );
    }
}

#[tokio::test]
async fn a_plugin_that_states_nothing_is_named_with_the_command_that_updates_it() {
    let ctx = holding("silent", |placed| {
        placed.speaks = vec!["media.serve@1.9".to_owned()];
    });

    let findings = found(&ctx).await;

    let command = "lemonfiber plugin update plex";
    assert!(
        matches!(findings.as_slice(), [one] if matches!(&one.verdict, Verdict::Warn(problem)
            if problem.remedies.iter().any(|remedy| remedy.detail.as_deref() == Some(command)))),
        "{findings:?}"
    );
}

#[tokio::test]
async fn a_record_that_cannot_be_read_is_said_to_be() {
    let ctx = holding("damaged", |_| {});
    let kept = crate::app::plugins::kept_at(&ctx).unwrap_or_default();
    assert!(std::fs::write(kept, "{").is_ok());

    let findings = found(&ctx).await;

    assert!(
        matches!(findings.as_slice(), [one] if matches!(one.verdict, Verdict::Fail(_))),
        "{findings:?}"
    );
}
