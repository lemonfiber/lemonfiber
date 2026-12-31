use std::sync::Arc;

use super::{RestoredCheck, CHECK};
use crate::app::fixtures::{keeping_apart, FakeArchive, CURRENT};
use crate::app::Ctx;
use crate::backup::SCHEMA;
use crate::doctor::{Category, Check, Verdict};
use crate::error::codes::restore::NOT_RECONCILED;
use crate::model::WIRES_AGAIN;

/// A machine on which what the last restore owes reads as `record`, or that owes nothing.
fn machine(record: Option<&str>) -> Ctx {
    let vault = Arc::new(FakeArchive::holding(CURRENT, SCHEMA));
    let ctx = keeping_apart(crate::test_support::a_context().build(), &vault);
    let at = ctx.archives.as_ref().map(|kept| kept.paths.restored());
    if let Some((at, record)) = at.zip(record) {
        assert!(crate::config::store::write(&at, record).is_ok());
    }
    ctx
}

/// What the check finds on the machine `ctx` is.
async fn found(ctx: &Ctx) -> Option<Verdict> {
    let check = RestoredCheck::new(ctx.clone());
    assert_eq!(check.category(), Category::Services);
    assert_eq!(check.reports().map(|one| one.check), Some(CHECK.to_owned()));
    let mut findings = check.run().await;
    assert_eq!(findings.len(), 1);
    findings.pop().map(|one| one.verdict)
}

#[tokio::test]
async fn a_machine_no_restore_owes_anything_passes() {
    assert!(matches!(
        found(&machine(None)).await,
        Some(Verdict::Pass { .. })
    ));
}

/// Each service is named with what it is owed, and wiring alone has a command of its own.
#[tokio::test]
async fn what_a_restore_still_owes_is_warned_of_with_what_does_it() {
    for (unwired, wires) in [("[\"sonarr\"]", true), ("[]", false)] {
        let record =
            format!("{{\"unwired\":{unwired},\"unchecked\":[\"sonarr\"],\"outside\":false}}");

        let Some(Verdict::Warn(problem)) = found(&machine(Some(&record))).await else {
            unreachable!("what is owed is a warning");
        };

        assert_eq!(problem.code, NOT_RECONCILED);
        assert!(
            problem
                .detail
                .as_ref()
                .is_some_and(|said| said.starts_with("Sonarr: ")),
            "{problem:?}"
        );
        let named = problem
            .remedies
            .iter()
            .any(|one| one.detail.as_deref() == Some(WIRES_AGAIN));
        assert_eq!(named, wires);
    }
}

#[tokio::test]
async fn a_record_that_cannot_be_read_leaves_it_unverified() {
    assert!(matches!(
        found(&machine(Some("[[not a record"))).await,
        Some(Verdict::Unverified { .. })
    ));
}

/// While whoever left is not kept out of the restored accounts, that is what is found, with who
/// it is about and why where that was tried.
#[tokio::test]
async fn a_household_not_kept_out_of_its_restored_accounts_is_a_failure() {
    let stuck = serde_json::json!({
        "plugin": "jellyfin",
        "services": ["jellyfin"],
        "staying": { "now": null, "removed": [], "opens": {} },
        "stuck": [{ "id": "b8e4", "name": "Bea", "why": "it refused" }],
        "at": crate::instant::Instant::from_seconds(5),
        "phase": "owed",
    });
    for (record, named) in [(stuck.to_string(), true), ("{".to_owned(), false)] {
        let env_file = crate::test_support::env_at("doctor-not-kept-out", "a-password");
        let mut ctx = machine(None);
        ctx.settings.env_file = Some(env_file.to_path_buf());
        crate::test_support::media::moved_in(&ctx);
        let at = ctx
            .archives
            .as_ref()
            .map(|kept| kept.paths.household_owed());
        assert!(at.is_some_and(|at| crate::config::store::write(&at, &record).is_ok()));

        let Some(Verdict::Fail(problem)) = found(&ctx).await else {
            unreachable!("nobody signs in on those accounts");
        };

        assert_eq!(problem.code, crate::error::codes::stack::SERVICE_SHUT);
        let detail = problem.detail.unwrap_or_default();
        assert_eq!(detail.contains("Bea: it refused"), named, "{detail}");
    }
}
