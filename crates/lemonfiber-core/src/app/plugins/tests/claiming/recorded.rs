//! What an install's claim leaves in the baseline: that lemonfiber holds the part, under
//! that install, kept only while the install stands.

use super::super::{installing, removing, source};
use super::{answering_claims, asked, baseline_of, claimed_over, claiming, CLAIM};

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
