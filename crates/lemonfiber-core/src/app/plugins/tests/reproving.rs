//! Proving an installed plugin's adapters again, and what it clears.

use super::speaking::{adapting, speaking};
use super::*;
use crate::app::plugins::conformance;
use crate::instant::Instant;

const PUBLISHED: [(&str, &str, u16); 1] = [("kiosk-adapter", "127.0.0.1", 8080)];

/// The speaking plugin installed, with an answer kept against it as outside a contract.
async fn kept_against(name: &str, speaks: &str) -> Ctx {
    let ctx = adapting(name, &PUBLISHED, speaks);
    assert!(
        installing(&ctx, &source(name, &speaking()))
            .await
            .is_ok_and(|done| done.install.is_some_and(|install| install.recorded))
    );
    conformance::witness(&ctx, "kiosk", "media.serve", None)
        .nonconforming("holdings", "the answer did not read");
    ctx
}

fn proving_again(plugin: &str, consent: super::super::Consent) -> Asked {
    Asked::Prove {
        plugin: plugin.to_owned(),
        consent,
    }
}

#[tokio::test]
async fn proving_a_plugin_again_says_what_it_would_ask_and_clear_and_asks_nothing() {
    let ctx = kept_against("reprove-reading", r#"["media.serve@1"]"#).await;

    let reading = report(
        plugins(
            &ctx,
            &proving_again("kiosk", super::super::Consent::default()),
        )
        .await,
    );
    let proof = reading.as_ref().and_then(|one| one.proof.clone());
    assert!(
        proof
            .as_ref()
            .is_some_and(|proof| !proof.asked && !proof.cleared)
    );
    assert_eq!(proof.as_ref().map(|proof| proof.kept.len()), Some(1));
    assert_eq!(
        proof.map(|proof| proof
            .proofs
            .iter()
            .map(|one| (one.proof.clone(), one.came_to.is_none()))
            .collect::<Vec<_>>()),
        Some(vec![("kiosk-adapter-speaks".to_owned(), true)])
    );
    assert!(reading.is_some_and(|one| one.agreement.is_some()));
    assert!(!conformance::fills(&ctx, "kiosk", "media.serve"));
}

#[tokio::test]
async fn a_pass_clears_every_answer_kept_against_the_plugin() {
    let ctx = kept_against("reprove-pass", r#"["media.serve@1"]"#).await;

    let proved = report(
        answered(
            &ctx,
            proving_again("kiosk", super::super::Consent::default()),
        )
        .await,
    )
    .and_then(|one| one.proof);

    assert!(proved.is_some_and(|proof| proof.asked && proof.cleared));
    assert!(conformance::fills(&ctx, "kiosk", "media.serve"));
    assert!(report(reading(&ctx).await).is_some_and(|listed| listed.nonconforming.is_empty()));
}

#[tokio::test]
async fn a_proof_that_does_not_hold_keeps_what_was_kept() {
    let ctx = kept_against("reprove-fail", r#"["media.serve@1"]"#).await;
    let ctx = ctx.with_http(Fake::always(lemonfiber_fixtures::http::Answer::reply(
        200,
        r#"{"speaks":["identity.source@1"],"upstream":"Kiosk","releases":[]}"#,
    )));

    let proved = report(
        answered(
            &ctx,
            proving_again("kiosk", super::super::Consent::default()),
        )
        .await,
    )
    .and_then(|one| one.proof);

    assert!(proved.is_some_and(|proof| {
        proof.asked
            && !proof.cleared
            && proof
                .proofs
                .first()
                .map(|one| came_to(one.came_to.as_ref()))
                == Some("failed".to_owned())
    }));
    assert!(!conformance::fills(&ctx, "kiosk", "media.serve"));
    assert!(report(reading(&ctx).await).is_some_and(|listed| listed.nonconforming.len() == 1));
}

#[tokio::test]
async fn proving_what_is_not_installed_or_a_moved_offer_is_refused() {
    let held = kept_against("reprove-refused", r#"["media.serve@1"]"#).await;
    let nothing = super::super::Consent::default;

    let (code, meaning) = refused(plugins(&held, &proving_again("kavita", nothing())).await);
    assert_eq!(code, "PLUGIN-39");
    assert!(meaning.contains("kiosk"), "{meaning}");
    let empty = ctx("reprove-empty");
    assert_eq!(
        refusal(plugins(&empty, &proving_again("kavita", nothing())).await),
        "PLUGIN-39"
    );
    assert_eq!(
        refusal(plugins(&held, &proving_again("kiosk", stale())).await),
        crate::error::codes::plugin::PLUGIN_OFFER_MOVED.to_string()
    );
}

#[tokio::test]
async fn proving_with_an_unreadable_record_or_no_stack_is_refused() {
    let held = kept_against("reprove-stackless", r#"["media.serve@1"]"#).await;
    let mut stackless = held.clone();
    stackless.settings.stack_dir = None;
    stackless.stack = crate::test_support::embedded();
    assert_eq!(
        refusal(
            answered(
                &stackless,
                proving_again("kiosk", super::super::Consent::default())
            )
            .await
        ),
        crate::error::codes::plugin::NOWHERE.to_string()
    );
    assert!(!conformance::fills(&held, "kiosk", "media.serve"));

    let _ = std::fs::write(
        record_of(&held).with_file_name(crate::config::paths::NONCONFORMING),
        "not a record",
    );
    assert_eq!(
        refusal(
            plugins(
                &held,
                &proving_again("kiosk", super::super::Consent::default())
            )
            .await
        ),
        crate::error::codes::plugin::UNRECORDED.to_string()
    );
}

#[tokio::test]
async fn an_update_proves_the_plugin_again_and_clears_what_was_kept() {
    let ctx = kept_against("reprove-update", r#"["media.serve@1"]"#).await;
    let next = speaking().replace(r#"version     = "1.2.0""#, r#"version     = "1.3.0""#);
    assert_ne!(next, speaking());

    let updated = updating(&ctx, &source("reprove-update-next", &next)).await;

    assert!(updated.is_ok(), "{updated:?}");
    assert!(conformance::fills(&ctx, "kiosk", "media.serve"));
    assert!(report(reading(&ctx).await).is_some_and(|listed| listed.nonconforming.is_empty()));
}

#[tokio::test]
async fn installing_again_proves_the_plugin_again_and_clears_what_was_kept() {
    let ctx = kept_against("reprove-reinstall", r#"["media.serve@1"]"#).await;
    assert!(removing(&ctx, "kiosk").await.is_ok());
    conformance::witness(&ctx, "kiosk", "media.serve", None)
        .nonconforming("holdings", "the answer did not read");
    assert!(!conformance::fills(&ctx, "kiosk", "media.serve"));

    let installed = installing(&ctx, &source("reprove-reinstall-again", &speaking())).await;

    assert!(installed.is_ok_and(|done| done.install.is_some_and(|install| install.recorded)));
    assert!(conformance::fills(&ctx, "kiosk", "media.serve"));
}

#[tokio::test]
async fn the_installed_plugins_name_each_answer_kept_against_one_with_when_and_why() {
    let ctx = kept_against("reprove-listed", r#"["media.serve@1"]"#).await;

    let listed = report(reading(&ctx).await).map(|listed| listed.nonconforming);

    let kept = listed.unwrap_or_default();
    let [one] = kept.as_slice() else {
        unreachable!("one answer was not listed: {kept:?}");
    };
    assert_eq!(
        (
            one.plugin.as_str(),
            one.capability.as_str(),
            one.operation.as_str(),
            one.why.as_str()
        ),
        (
            "kiosk",
            "media.serve",
            "holdings",
            "the answer did not read"
        )
    );
    assert!(one.at > Instant::EPOCH, "{}", one.at);
}
