//! A part an up installs that its adapter claims: claimed by the install and recorded
//! lemonfiber's, judged no further by that up, and left running on that record by a later
//! up whose adapter cannot say who holds it.

use std::sync::Arc;

use async_trait::async_trait;
use lemonfiber_fixtures::http::{Answer, Fake};
use tokio::sync::mpsc::Receiver;

use super::super::fetching::Serving;
use super::super::stack_of;
use super::{no_offer, up, watching, yes};
use crate::app::Ctx;
use crate::ports::docker::{
    Container, Engine, ExecOutput, Failure, Health, Lifecycle, LogLine, LogQuery, Stats,
};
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

/// An engine holding the claimed part's container only once `serving` has brought the
/// form up.
struct Appearing {
    /// What the engine holds before.
    before: Reporting,
    /// What it holds after.
    after: Reporting,
    /// The runner the form is brought up by.
    serving: Arc<Serving>,
}

impl Appearing {
    /// What the engine holds now.
    fn now(&self) -> &Reporting {
        if super::brought_the_form_up(&self.serving) {
            &self.after
        } else {
            &self.before
        }
    }
}

#[async_trait]
impl Engine for Appearing {
    async fn list(&self, project: &str) -> Result<Vec<Container>, Failure> {
        self.now().list(project).await
    }

    async fn exec(&self, container: &str, argv: &[String]) -> Result<ExecOutput, Failure> {
        self.now().exec(container, argv).await
    }

    async fn stats(&self, project: &str) -> Result<Receiver<(String, Stats)>, Failure> {
        self.now().stats(project).await
    }

    async fn logs(
        &self,
        project: &str,
        services: &[String],
        query: LogQuery,
    ) -> Result<Receiver<LogLine>, Failure> {
        self.now().logs(project, services, query).await
    }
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
                r#"{"speaks":["owner.claim@1","media.serve@1"],"upstream":"Navidrome","releases":[{"version":"0.65.0","digest":"sha256:9e53a54af883627d7c4ca54a7a11c804e4b89844544eb715656fa93badce0ce4"}]}"#,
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
        Reporting::holding(&running, Lifecycle::Running, Health::Healthy).publishing(&[(
            CLAIMING,
            "127.0.0.1",
            8080,
        )])
    };
    let said = |text: &str| Answer::reply(200, format!("\"{text}\""));
    let http = claimed_over(vec![
        Answer::reply(401, ""),
        said("open"),
        said("ours"),
        said("open"),
    ]);
    ctx.seams.engine = Arc::new(Appearing {
        before: holding(false),
        after: holding(true),
        serving: serving.clone(),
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
    assert!(
        installed
            .as_ref()
            .is_ok_and(|one| one.first == crate::model::FirstStart::default()),
        "{installed:?}"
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
