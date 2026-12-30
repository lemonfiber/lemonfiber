use super::{UnprovenCheck, CHECK};
use crate::app::Ctx;
use crate::doctor::{Category, Check, Verdict};
use crate::error::codes::stack::SERVICE_OWED;
use crate::plugin::{Mark, Stands};
use crate::test_support::{a_context, a_mark, a_placed, an_installed, env_at};

/// The machine `name`, with a plugin of two services installed that carry `marked`.
fn machine(name: &str, marked: Vec<Mark>) -> Ctx {
    let env_file = env_at(name, "a-password");
    let ctx = a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build();
    let services = ["tunnel", "adapter"].map(|one| a_placed(one, &[], None));
    let mut one = an_installed("tunnelled", services.to_vec());
    one.marked = marked;
    let mut register = crate::app::plugins::read_or_empty(&ctx);
    assert!(register.record(one).is_ok());
    let at = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(at.as_deref(), &register).is_ok());
    ctx
}

/// What the check finds on `ctx`.
async fn found(ctx: Ctx) -> Option<Verdict> {
    let check = UnprovenCheck::new(ctx);
    assert_eq!(check.category(), Category::Services);
    assert_eq!(check.reports().map(|one| one.check), Some(CHECK.to_owned()));
    let mut findings = check.run().await;
    assert_eq!(findings.len(), 1);
    findings.pop().map(|one| one.verdict)
}

/// Each marked service is named as it stands, and its plugin once with what asks it again.
#[tokio::test]
async fn each_marked_service_is_named_with_the_command_that_asks_it_again() {
    let running = Mark {
        stands: Stands::Running { because: None },
        ..a_mark("adapter")
    };
    let ctx = machine("unproven-marked", vec![a_mark("tunnel"), running]);

    let Some(Verdict::Fail(problem)) = found(ctx).await else {
        unreachable!("a proof did not hold")
    };

    assert_eq!(problem.code, SERVICE_OWED);
    assert!(problem.summary.contains("tunnel is held back"));
    assert!(problem
        .summary
        .contains("adapter runs, and could not be stopped"));
    let ways: Vec<_> = problem
        .remedies
        .iter()
        .map(|one| one.detail.as_deref())
        .collect();
    assert_eq!(ways, [Some("lemonfiber plugin prove tunnelled")]);
}

#[tokio::test]
async fn nothing_marked_passes_and_a_record_that_cannot_be_read_is_not_a_pass() {
    let ctx = machine("unproven-none", Vec::new());
    assert!(matches!(
        found(ctx.clone()).await,
        Some(Verdict::Pass { .. })
    ));
    let at = crate::app::plugins::kept_at(&ctx).unwrap_or_default();
    assert!(std::fs::write(at, "{").is_ok());
    assert!(matches!(found(ctx).await, Some(Verdict::Unverified { .. })));
}
