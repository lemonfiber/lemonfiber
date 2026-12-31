//! Proving an installed plugin's adapters again, and what it clears.

use super::speaking::{adapting, speaking};
use super::*;
use crate::app::plugins::conformance;
use crate::instant::Instant;

const PUBLISHED: [(&str, &str, u16); 1] = [("komga-adapter", "127.0.0.1", 8080)];

/// The speaking plugin installed, with an answer kept against it as outside a contract.
async fn kept_against(name: &str, speaks: &str) -> Ctx {
    let ctx = adapting(name, &PUBLISHED, speaks);
    assert!(installing(&ctx, &source(name, &speaking()))
        .await
        .is_ok_and(|done| done.install.is_some_and(|install| install.recorded)));
    conformance::witness(&ctx, "komga", "media.serve", None)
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
            &proving_again("komga", super::super::Consent::default()),
        )
        .await,
    );
    let proof = reading.as_ref().and_then(|one| one.proof.clone());
    assert!(proof
        .as_ref()
        .is_some_and(|proof| !proof.asked && !proof.cleared));
    assert_eq!(proof.as_ref().map(|proof| proof.kept.len()), Some(1));
    assert_eq!(
        proof.map(|proof| proof
            .proofs
            .iter()
            .map(|one| (one.proof.clone(), one.came_to.is_none()))
            .collect::<Vec<_>>()),
        Some(vec![("komga-adapter-speaks".to_owned(), true)])
    );
    assert!(reading.is_some_and(|one| one.agreement.is_some()));
    assert!(!conformance::fills(&ctx, "komga", "media.serve"));
}

#[tokio::test]
async fn a_pass_clears_every_answer_kept_against_the_plugin() {
    let ctx = kept_against("reprove-pass", r#"["media.serve@1"]"#).await;

    let proved = report(
        answered(
            &ctx,
            proving_again("komga", super::super::Consent::default()),
        )
        .await,
    )
    .and_then(|one| one.proof);

    assert!(proved.is_some_and(|proof| proof.asked && proof.cleared));
    assert!(conformance::fills(&ctx, "komga", "media.serve"));
    assert!(report(reading(&ctx).await).is_some_and(|listed| listed.nonconforming.is_empty()));
}

#[tokio::test]
async fn a_proof_that_does_not_hold_keeps_what_was_kept() {
    let ctx = kept_against("reprove-fail", r#"["media.serve@1"]"#).await;
    let ctx = ctx.with_http(Fake::always(lemonfiber_fixtures::http::Answer::reply(
        200,
        r#"{"speaks":["identity.source@1"],"upstream":"Komga","releases":[]}"#,
    )));

    let proved = report(
        answered(
            &ctx,
            proving_again("komga", super::super::Consent::default()),
        )
        .await,
    )
    .and_then(|one| one.proof);

    assert!(proved.is_some_and(|proof| proof.asked
        && !proof.cleared
        && proof
            .proofs
            .first()
            .map(|one| came_to(one.came_to.as_ref()))
            == Some("failed".to_owned())));
    assert!(!conformance::fills(&ctx, "komga", "media.serve"));
    assert!(report(reading(&ctx).await).is_some_and(|listed| listed.nonconforming.len() == 1));
}

/// What a service wrote last is said beside its proof where asking it established nothing, and not
/// where it answered.
#[tokio::test(start_paused = true)]
async fn what_a_service_wrote_last_is_said_beside_a_proof_that_established_nothing() {
    for (name, answers, said) in [
        ("reprove-said", false, &["migrating"][..]),
        ("reprove-unsaid", true, &[]),
    ] {
        let mut ctx = kept_against(name, r#"["media.serve@1"]"#).await;
        ctx.seams.engine = Arc::new(
            Reporting::holding(&["komga-adapter"], Lifecycle::Running, Health::Healthy)
                .publishing(&PUBLISHED)
                .saying("komga-adapter", "migrating"),
        );
        if !answers {
            ctx = ctx.with_http(Fake::silent());
        }

        let consent = super::super::Consent::default();
        let proved = report(answered(&ctx, proving_again("komga", consent)).await);

        let proofs = proved.and_then(|one| one.proof).map(|one| one.proofs);
        let first = proofs.unwrap_or_default().into_iter().next();
        let first = first.unwrap_or_else(|| unreachable!("its adapter is asked"));
        assert_eq!(first.said, said, "{first:?}");
    }
}

#[tokio::test]
async fn proving_what_is_not_installed_or_a_moved_offer_is_refused() {
    let held = kept_against("reprove-refused", r#"["media.serve@1"]"#).await;
    let nothing = super::super::Consent::default;

    let (code, meaning) = refused(plugins(&held, &proving_again("kavita", nothing())).await);
    assert_eq!(code, "PLUGIN-39");
    assert!(meaning.contains("komga"), "{meaning}");
    let empty = ctx("reprove-empty");
    assert_eq!(
        refusal(plugins(&empty, &proving_again("kavita", nothing())).await),
        "PLUGIN-39"
    );
    assert_eq!(
        refusal(plugins(&held, &proving_again("komga", stale())).await),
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
                proving_again("komga", super::super::Consent::default())
            )
            .await
        ),
        crate::error::codes::plugin::NOWHERE.to_string()
    );
    assert!(!conformance::fills(&held, "komga", "media.serve"));

    let _ = std::fs::write(
        record_of(&held).with_file_name(crate::config::paths::NONCONFORMING),
        "not a record",
    );
    assert_eq!(
        refusal(
            plugins(
                &held,
                &proving_again("komga", super::super::Consent::default())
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
    assert!(conformance::fills(&ctx, "komga", "media.serve"));
    assert!(report(reading(&ctx).await).is_some_and(|listed| listed.nonconforming.is_empty()));
}

#[tokio::test]
async fn installing_again_proves_the_plugin_again_and_clears_what_was_kept() {
    let ctx = kept_against("reprove-reinstall", r#"["media.serve@1"]"#).await;
    assert!(removing(&ctx, "komga").await.is_ok());
    conformance::witness(&ctx, "komga", "media.serve", None)
        .nonconforming("holdings", "the answer did not read");
    assert!(!conformance::fills(&ctx, "komga", "media.serve"));

    let installed = installing(&ctx, &source("reprove-reinstall-again", &speaking())).await;

    assert!(installed.is_ok_and(|done| done.install.is_some_and(|install| install.recorded)));
    assert!(conformance::fills(&ctx, "komga", "media.serve"));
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
            "komga",
            "media.serve",
            "holdings",
            "the answer did not read"
        )
    );
    assert!(one.at > Instant::EPOCH, "{}", one.at);
}

/// Mark each of `services` of the speaking plugin as owed `proofs` that did not hold.
fn owed_by(ctx: &Ctx, services: &[&str], proofs: &[&str]) {
    let mut register = crate::app::plugins::read_or_empty(ctx);
    register.changing("komga", |one| {
        one.owed = proofs.iter().map(|id| (*id).to_owned()).collect();
        let marks = services.iter().map(|one| crate::test_support::a_mark(one));
        one.mark(marks.collect());
    });
    assert!(crate::app::record::keep(Some(&record_of(ctx)), &register).is_ok());
}

/// An adapter that could not be stopped is asked as it runs, and what it came to then is what is
/// said of its proof: it is not asked twice.
#[tokio::test]
async fn an_adapter_left_running_is_asked_as_it_runs_and_once() {
    let ctx = kept_against("reprove-running", r#"["media.serve@1"]"#).await;
    owed_by(&ctx, &["komga-adapter"], &["komga-adapter-speaks"]);

    let consent = super::super::Consent::default();
    let done = report(answered(&ctx, proving_again("komga", consent)).await);

    let proof = done.and_then(|one| one.proof);
    let Some(proof) = proof else {
        unreachable!("it says what proving came to")
    };
    assert_eq!(proof.runs, ["komga-adapter"]);
    assert!(proof.starts.is_empty() && proof.cleared, "{proof:?}");
    let came = |proofs: &[crate::plugin::Proving]| {
        let mut each = proofs.iter();
        each.find(|one| one.proof == "komga-adapter-speaks")
            .and_then(|one| one.came_to.clone())
    };
    assert!(came(&proof.first.proved).is_some());
    assert_eq!(came(&proof.proofs), came(&proof.first.proved));
}

/// Where what runs does not hold and cannot be stopped, what is held back beside it is not started,
/// and that is said.
#[tokio::test]
async fn nothing_is_started_beside_an_adapter_that_cannot_be_stopped() {
    let mut ctx = kept_against("reprove-unstopped", r#"["media.serve@1"]"#).await;
    owed_by(
        &ctx,
        &["komga", "komga-adapter"],
        &["answers", "komga-adapter-speaks"],
    );
    let runner = Keyed::answering(
        vec![("stop", Ok(engine_refused("no such container")))],
        Ok(spoke("")),
    );
    ctx.seams.runner = runner.clone();
    let ctx = ctx.with_http(Fake::always(lemonfiber_fixtures::http::Answer::reply(
        200,
        r#"{"speaks":["identity.source@1"],"upstream":"Komga","releases":[]}"#,
    )));

    let consent = super::super::Consent::default();
    let done = report(answered(&ctx, proving_again("komga", consent)).await);

    let proof = done.and_then(|one| one.proof);
    let why = proof.as_ref().and_then(|one| one.unstarted.clone());
    let why = why.map(|why| why.why()).unwrap_or_default();
    assert!(why.starts_with("komga was not started"), "{proof:?}");
    assert!(proof.is_some_and(|one| !one.cleared));
    assert!(!runner.ran("up"));
}
