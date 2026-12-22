//! An update holding back a service a proof is owed: the new version's, and the old one's
//! put back.

use std::sync::Arc;

use lemonfiber_fixtures::support::{spoke, Recording};

use super::super::{
    answering, counted, installing, next, on, proving, reading, report, source, update, updating,
    PROVING,
};

/// An update to a version whose service is held back for a value only the operator gives
/// does not start it and does not ask its proofs: the new version is recorded owing them.
#[tokio::test]
async fn an_update_to_a_held_back_version_starts_nothing_new_and_owes_its_proofs() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = proving("update-owed", runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source("update-owed", PROVING)).await),
        Some(1)
    );
    let upped = || {
        runner
            .seen()
            .into_iter()
            .filter(|argv| argv.iter().any(|word| word == "up"))
            .count()
    };
    let before = upped();
    let held = next().replace(
        "[[proof]]",
        "[service.env]\nKOMGA_TOKEN = { setting = \"komga:token\", default = \"\", recorded_with = \
         \"0000\" }\n\n[[proof]]",
    );

    let done = update(updating(&ctx, &source("update-owed-next", &held)).await);

    assert_eq!(done.as_ref().map(|one| one.install.recorded), Some(true));
    assert_eq!(upped(), before, "the held-back version was not started");
    let owed = report(reading(&ctx).await).map(|one| {
        one.installed
            .into_iter()
            .map(|installed| (installed.version, installed.owed))
            .collect::<Vec<_>>()
    });
    assert_eq!(
        owed,
        Some(vec![("1.3.0".to_owned(), vec!["answers".to_owned()])])
    );
}

/// How many starts an update of the `name` install, whose new version does not hold, ran,
/// the old version owing its proof where `owed`, and what the old version came back as.
async fn put_back(name: &str, owed: bool) -> (usize, Option<(String, bool)>) {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = proving(name, runner.clone(), answering(200));
    assert_eq!(
        counted(installing(&ctx, &source(name, PROVING)).await),
        Some(1)
    );
    if owed {
        let mut register =
            crate::app::plugins::read(&ctx).unwrap_or_else(|_| crate::plugin::Register::empty());
        register.changing("komga", |one| one.owed = vec!["answers".to_owned()]);
        assert!(
            crate::app::record::keep(crate::app::plugins::kept_at(&ctx).as_deref(), &register)
                .is_ok()
        );
    }
    ctx = ctx.with_http(answering(503));
    let upped = || {
        runner
            .seen()
            .into_iter()
            .filter(|argv| argv.iter().any(|word| word == "up"))
            .count()
    };
    let before = upped();
    let failed = update(updating(&ctx, &source(&format!("{name}-next"), &next())).await);
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    (
        upped() - before,
        failed
            .and_then(|one| one.restored)
            .map(|one| (one.version, one.placed)),
    )
}

/// An update whose new version does not hold puts the old one back without starting a
/// service the old one owes a proof: it stays held back until that proof holds.
#[tokio::test]
async fn an_update_put_back_starts_no_service_its_old_version_owes_a_proof() {
    let (owing, restored) = put_back("update-owed-back", true).await;
    let (paid, _) = put_back("update-paid-back", false).await;

    assert_eq!(restored, Some(("1.2.0".to_owned(), true)));
    assert_eq!(
        owing + 1,
        paid,
        "the old version's owed service was not started"
    );
}
