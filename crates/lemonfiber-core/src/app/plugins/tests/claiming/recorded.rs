//! What an install's claim leaves in the baseline: that lemonfiber holds the part, under
//! that install, kept only while the install stands and carried across an update.

use std::sync::Arc;

use super::super::{installing, removing, source, updating};
use super::{answering_claims, asked, baseline_of, claimed_over, claiming, CLAIM};
use crate::ports::http::Http;

/// A recipe run before the install is recorded, whose one call nothing answers.
const PREPARING: &str = r#"
[[recipe]]
id    = "prepare"
title = "Prepare the library"
why   = "To have it ready"

[[recipe.step]]
id     = "prepare"
call   = { method = "POST", to = "komga", path = "/api/prepare" }
expect = { status = 200 }

[requires]
capabilities = ["recipe.run"]
"#;

/// What the baseline at `ctx` records of who holds the part.
fn recorded(ctx: &crate::app::Ctx) -> Option<String> {
    let (baseline, _) = crate::seed::run::load_baseline(ctx).starting();
    baseline
        .expected("komga", crate::seed::run::owning::FIELD)
        .map(str::to_owned)
}

#[tokio::test]
async fn an_install_put_back_after_its_claim_leaves_no_record_that_lemonfiber_holds_the_part() {
    let http = answering_claims(&["", "ours"], "ours", 200);
    let ctx = claimed_over("claim-recorded-put-back", &http);

    let failed = installing(
        &ctx,
        &source("claim-put-back", &format!("{}{PREPARING}", claiming())),
    )
    .await
    .err();

    assert!(
        failed
            .as_ref()
            .is_some_and(|one| one.meaning.starts_with("The install was put back")),
        "{failed:?}"
    );
    assert_eq!(asked(&http, CLAIM), 1, "the part was claimed first");
    assert!(baseline_of(&ctx).exists(), "the claim was recorded");
    assert_eq!(recorded(&ctx), None);
}

#[tokio::test]
async fn a_plugin_removed_leaves_no_record_that_lemonfiber_holds_its_part() {
    let http = answering_claims(&["", "ours"], "ours", 200);
    let ctx = claimed_over("claim-recorded-removed", &http);
    let installed = installing(&ctx, &source("claim-removed", &claiming())).await;
    assert!(installed.is_ok(), "{installed:?}");
    assert_eq!(recorded(&ctx).as_deref(), Some("ours"));

    let removed = removing(&ctx, "komga").await;

    assert!(removed.is_ok(), "{removed:?}");
    assert_eq!(recorded(&ctx), None);
}

/// Whether a start of the part at `ctx`, whose adapter answers 500 to who holds it, leaves
/// it running on lemonfiber's record rather than stopping it.
async fn left_on_its_record(ctx: &mut crate::app::Ctx) -> bool {
    ctx.seams.http = answering_claims(&["500"], "ours", 200) as Arc<dyn Http>;
    let started = ["komga".to_owned()];
    let Ok(asked) = crate::seed::run::owning::claimed_at_start(ctx, &started, (None, &[])).await
    else {
        unreachable!("what is installed could not be read")
    };
    asked
        .iter()
        .map(|one| (one.part.as_str(), one.unconfirmed))
        .eq([("komga", true)])
}

/// The claiming plugin's manifest at the next version.
fn next(manifest: &str) -> String {
    manifest.replace(r#"version     = "1.2.0""#, r#"version     = "1.3.0""#)
}

#[tokio::test(start_paused = true)]
async fn a_part_claimed_and_then_updated_is_left_running_on_its_record_by_a_start_that_cannot_ask()
{
    let http = answering_claims(&["", "ours"], "ours", 200);
    let mut ctx = claimed_over("claim-recorded-updated", &http);
    let manifest = claiming();
    let installed = installing(&ctx, &source("claim-recorded-updated", &manifest)).await;
    assert!(installed.is_ok(), "{installed:?}");
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    ctx.seams.http = answering_claims(&["ours", "", "ours"], "ours", 200) as Arc<dyn Http>;

    let updated = updating(
        &ctx,
        &source("claim-recorded-updated-next", &next(&manifest)),
    )
    .await;

    assert!(updated.is_ok(), "{updated:?}");
    assert_eq!(recorded(&ctx).as_deref(), Some("ours"));
    assert!(left_on_its_record(&mut ctx).await);
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_update_was_put_back_is_left_running_on_its_record_by_a_start_that_cannot_ask()
{
    let http = answering_claims(&["", "ours"], "ours", 200);
    let mut ctx = claimed_over("claim-recorded-unwound", &http);
    let manifest = claiming();
    let installed = installing(&ctx, &source("claim-recorded-unwound", &manifest)).await;
    assert!(installed.is_ok(), "{installed:?}");
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let again = answering_claims(&["ours", "", "ours"], "ours", 200);
    ctx.seams.http = Arc::clone(&again) as Arc<dyn Http>;
    let failing = format!("{}{PREPARING}", next(&manifest));

    let updated = updating(&ctx, &source("claim-recorded-unwound-next", &failing)).await;

    assert!(updated.is_err(), "{updated:?}");
    assert!(
        asked(&again, "/api/prepare") > 0,
        "the new version got as far as its recipe"
    );
    assert_eq!(recorded(&ctx).as_deref(), Some("ours"));
    assert!(left_on_its_record(&mut ctx).await);
}

#[tokio::test(start_paused = true)]
async fn a_part_first_claimed_by_an_update_that_was_put_back_is_left_with_no_record() {
    let http = answering_claims(&["", "ours"], "ours", 200);
    let mut ctx = claimed_over("claim-recorded-unclaimed", &http);
    let manifest = claiming();
    let installed = installing(&ctx, &source("claim-recorded-unclaimed", &manifest)).await;
    assert!(installed.is_ok(), "{installed:?}");
    let Ok(register) = crate::app::plugins::read(&ctx) else {
        unreachable!("what is installed could not be read")
    };
    for one in register.installed() {
        crate::seed::run::owning::forgotten(&ctx, one);
    }
    assert_eq!(
        recorded(&ctx),
        None,
        "the version it replaces never claimed it"
    );
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let again = answering_claims(&["ours", "", "ours"], "ours", 200);
    ctx.seams.http = Arc::clone(&again) as Arc<dyn Http>;
    let failing = format!("{}{PREPARING}", next(&manifest));

    let updated = updating(&ctx, &source("claim-recorded-unclaimed-next", &failing)).await;

    assert!(updated.is_err(), "{updated:?}");
    assert_eq!(asked(&again, CLAIM), 1, "the new version claimed it");
    assert_eq!(recorded(&ctx), None);
    assert!(!left_on_its_record(&mut ctx).await);
}

#[tokio::test(start_paused = true)]
async fn a_part_an_update_held_back_is_not_carried_to_the_new_install_on_its_record() {
    let http = answering_claims(&["", "ours"], "ours", 200);
    let mut ctx = claimed_over("claim-recorded-held", &http);
    let manifest = claiming();
    let installed = installing(&ctx, &source("claim-recorded-held", &manifest)).await;
    assert!(installed.is_ok(), "{installed:?}");
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let again = answering_claims(&["ours", "", "ours"], "ours", 200);
    ctx.seams.http = Arc::clone(&again) as Arc<dyn Http>;
    let held = next(&manifest).replacen(
        "[[proof]]",
        "[service.env]\nKOMGA_TOKEN = { setting = \"komga:token\", default = \"\", recorded_with = \
         \"0000\" }\n\n[[proof]]",
        1,
    );

    let updated = updating(&ctx, &source("claim-recorded-held-next", &held)).await;

    assert!(updated.is_ok(), "{updated:?}");
    assert_eq!(asked(&again, CLAIM), 0, "the update asked no claim");
    assert_eq!(recorded(&ctx).as_deref(), Some("ours"));
    assert!(!left_on_its_record(&mut ctx).await);
}

#[tokio::test(start_paused = true)]
async fn a_part_an_update_found_open_after_its_claim_was_refused_loses_its_record_when_put_back() {
    let http = answering_claims(&["", "ours"], "ours", 200);
    let mut ctx = claimed_over("claim-recorded-refused", &http);
    let manifest = claiming();
    let installed = installing(&ctx, &source("claim-recorded-refused", &manifest)).await;
    assert!(installed.is_ok(), "{installed:?}");
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let again = answering_claims(&["ours", "", "open"], "refused", 200);
    ctx.seams.http = Arc::clone(&again) as Arc<dyn Http>;

    let updated = updating(
        &ctx,
        &source("claim-recorded-refused-next", &next(&manifest)),
    )
    .await;

    let recorded_back = updated
        .as_ref()
        .ok()
        .and_then(|one| one.update.as_ref())
        .map(|one| one.install.recorded);
    assert_eq!(recorded_back, Some(false), "{updated:?}");
    assert_eq!(asked(&again, CLAIM), 1, "the new version asked its claim");
    assert_eq!(recorded(&ctx).as_deref(), Some("not-ours"));
    assert!(!left_on_its_record(&mut ctx).await);
}
