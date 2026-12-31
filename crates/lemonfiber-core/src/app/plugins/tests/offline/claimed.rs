//! A part an up installs that its adapter claims: claimed by the install and recorded
//! lemonfiber's, judged no further by that up, and left running on that record by a later
//! up whose adapter cannot say who holds it.

use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Switched;

use super::super::fetching::Serving;
use super::super::stack_of;
use super::{no_offer, up, watching, yes};
use crate::app::Ctx;
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::Reporting;

/// Where the part is claimed.
const CLAIM: &str = "/lemonfiber/owner.claim/v1/claim";

/// How many times `http` was asked the claim.
fn claims(http: &Fake) -> usize {
    http.requests()
        .iter()
        .filter(|one| one.url.ends_with(CLAIM))
        .count()
}

/// The part an up installs here that its adapter claims.
const CLAIMED: &str = "navidrome";

/// The adapter in front of [`CLAIMED`].
const CLAIMING: &str = "navidrome-adapter";

/// A transport [`CLAIMED`] and its adapter answer on: its proof refused unsigned, its
/// adapter saying it answers, what it speaks and its release, the claim made, and `owner`
/// in turn to who holds the part, the first of them to a call without the key.
fn claimed_over(owner: Vec<Answer>) -> Arc<Fake> {
    let (at, declared) = super::super::speaking::declares();
    Fake::by_path_in_turn(vec![
        (at, vec![declared]),
        (
            "/api/album",
            vec![Answer::reply(401, r#"{"error":"Not authenticated"}"#)],
        ),
        (
            "/lemonfiber/adapter/v1/about",
            vec![Answer::reply(
                200,
                r#"{"speaks":["owner.claim@1","media.serve@1"],"upstream":"Navidrome","releases":[{"version":"0.66.0","digest":"sha256:3df0fca81d2b81d3ccff31ab654dff091f87925aaf88ff1724fc4a6baed2e04f"}]}"#,
            )],
        ),
        (
            "/lemonfiber/adapter/v1/ready",
            vec![Answer::reply(200, "true")],
        ),
        (CLAIM, vec![Answer::reply(200, "\"ours\"")]),
        ("/lemonfiber/owner.claim/v1/owner", owner),
        ("", vec![Answer::reply(401, "")]),
    ])
}

/// Whether any of `serving`'s commands stopped [`CLAIMED`].
fn stopped_the_claimed(serving: &Serving) -> bool {
    serving.ran().iter().any(|argv| {
        argv.iter().any(|word| word == "stop")
            && argv
                .iter()
                .any(|word| word == CLAIMED || word == &format!("id-{CLAIMED}"))
    })
}

/// A part an up installs is claimed by its install and recorded lemonfiber's, and judged
/// no further by that up, though its adapter says it is open again once claimed; a later
/// up whose adapter cannot say who holds it leaves it running on that record, saying so.
#[tokio::test(start_paused = true)]
async fn a_part_an_up_installs_is_claimed_by_the_install_and_left_on_its_record_by_the_next_up() {
    let serving = watching();
    let mut ctx = super::super::embedding::unmoved("offline-claimed", &serving);
    ctx.seams.runner = serving.clone();
    let holding = |claimed: bool| {
        let running: Vec<&str> = lemonfiber_fixtures::stack::LIBRARY
            .iter()
            .copied()
            .filter(|service| claimed || *service != CLAIMED)
            .chain([CLAIMING])
            .collect();
        Reporting::holding(&running, Lifecycle::Running, Health::Healthy)
            .publishing(&[(CLAIMING, "127.0.0.1", 8080), (CLAIMED, "0.0.0.0", 4533)])
    };
    let said = |text: &str| Answer::reply(200, format!("\"{text}\""));
    let http = claimed_over(vec![
        Answer::reply(401, ""),
        said("open"),
        said("ours"),
        said("open"),
    ]);
    let up_ran = serving.clone();
    ctx.seams.engine = Arc::new(Switched {
        before: Arc::new(holding(false)),
        after: Arc::new(holding(true)),
        switched: Box::new(move || super::brought_the_form_up(&up_ran)),
    });
    let _ = std::fs::remove_dir_all(crate::plugin::configuration(&stack_of(&ctx), CLAIMED));
    let ctx = ctx.with_http(http.clone());
    let recorded = |ctx: &Ctx| {
        let (baseline, _) = crate::seed::run::load_baseline(ctx).starting();
        baseline
            .expected(CLAIMED, crate::seed::run::owning::FIELD)
            .map(str::to_owned)
    };
    let offer = up(&ctx, None).await.ok().and_then(yes);
    assert!(offer.is_some());

    let installed = up(&ctx, offer).await;

    assert!(no_offer(&installed), "{installed:?}");
    let first = installed.as_ref().ok().map(|one| one.first.clone());
    let (unowned, judged): (Vec<_>, _) = first
        .map(|mut first| (std::mem::take(&mut first.unowned), first))
        .unwrap_or_default();
    assert_eq!(judged, crate::model::FirstStart::default());
    assert!(
        !unowned.is_empty() && unowned.iter().all(|one| one.service != CLAIMED),
        "{unowned:?}"
    );
    assert_eq!(recorded(&ctx).as_deref(), Some("ours"));
    assert_eq!(claims(&http), 1);
    assert!(!stopped_the_claimed(&serving), "{:?}", serving.ran());

    let ctx = ctx.with_http(claimed_over(vec![Answer::reply(500, "")]));
    let next = up(&ctx, None).await;

    let unchecked: Vec<String> = next
        .as_ref()
        .map(|one| {
            one.first
                .unchecked
                .iter()
                .map(|one| one.service.clone())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(unchecked, [CLAIMED], "{next:?}");
    assert_eq!(recorded(&ctx).as_deref(), Some("ours"));
    assert!(!stopped_the_claimed(&serving), "{:?}", serving.ran());
}
