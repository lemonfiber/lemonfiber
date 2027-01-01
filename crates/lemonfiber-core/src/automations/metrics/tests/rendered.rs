//! The renderer filling `metrics.render`: asked what it holds by the proof, named by the read,
//! provisioned again by regenerating, and the pipeline listed among the automations.

use std::sync::Arc;

use lemonfiber_contract::capabilities::metrics::render;
use lemonfiber_contract::wire::Kind;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_ports::service::{Dashboard, Handed};

use super::super::renderer::{self, Keyed, QUERY};
use super::super::{MetricsAction, dashboards, store, woken};
use super::{PAGE, SONARR, exporter, machine_of, shown};
use crate::app::Ctx;
use crate::model::{AutomationKind, ProofState};
use crate::test_support::adapted::{answered, asked_at, refused};
use crate::test_support::{a_placed, an_installed};

/// The service filling `metrics.render`, and the plugin bringing it.
const RENDERER: &str = "grafana";

/// The port the renderer's adapter answers on.
const PORT: u16 = 3030;

/// Where the renderer is asked what it holds.
const DASHBOARDS: &str = "/lemonfiber/metrics.render/v1/dashboards";

/// Where the renderer is provisioned.
const PROVISION: &str = "/lemonfiber/metrics.render/v1/provision";

/// A machine scraping Sonarr's exporter for a series it answers beside a renderer whose
/// adapter answers as `answers` do, its key held beside its configuration in the stack where
/// `keyed`, with the web interface's address written.
fn rendering(
    name: &str,
    answers: Vec<(&'static str, Answer)>,
    keyed: bool,
) -> (Scratch, Ctx, Arc<Fake>) {
    let mut sonarr = a_placed(SONARR, &[], None);
    sonarr.fields.metrics = Some(exporter(9707, &["sonarr_up"]));
    let mut grafana = a_placed(RENDERER, &[render::CAPABILITY], Some(PORT));
    grafana.speaks = vec![format!("{}@{}", render::CAPABILITY, render::MAJOR)];
    let mut routes = vec![(":49153/metrics", Answer::reply(200, PAGE))];
    routes.extend(answers);
    let http = Fake::by_path(routes);
    let (project, mut ctx) = machine_of(
        name,
        vec![
            an_installed("exporters", vec![sonarr]),
            an_installed(RENDERER, vec![grafana]),
        ],
        &[
            (SONARR, "127.0.0.1", 49_153, 9707),
            (RENDERER, "127.0.0.1", PORT, PORT),
        ],
        http.clone(),
    );
    let stack =
        crate::app::targets::project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref())
            .unwrap_or_default();
    let key = crate::plugin::key_file(&stack, RENDERER);
    let _ = std::fs::create_dir_all(key.parent().unwrap_or(&key));
    let _ = std::fs::write(&key, if keyed { "the-key" } else { "" });
    ctx.settings.companion = Some(project.to_path_buf());
    ctx.settings.events_address = Some("https://lemonfiber.example:8471".to_owned());
    (project, ctx, http)
}

#[tokio::test]
async fn the_proof_asks_the_renderer_what_it_holds_and_the_read_names_what_drifted() {
    let (_project, ctx, _) = rendering(
        "metrics-rendered-held",
        vec![(DASHBOARDS, answered(&Vec::<Dashboard>::new()))],
        true,
    );
    let kept = store::at(&ctx).unwrap_or_else(|| unreachable!());
    woken(&ctx, Some(&kept), &mut store::Open::default()).await;

    let proved = shown(&ctx, MetricsAction::Prove)
        .await
        .unwrap_or_else(|| unreachable!());

    let Some(renderer) = proved.renderer else {
        unreachable!("{proved:?}")
    };
    assert_eq!(renderer.service, RENDERER);
    assert_eq!(
        renderer.drifted,
        vec![SONARR.to_owned(), dashboards::STACK.to_owned()]
    );
    assert_eq!(proved.proof.state, ProofState::Unproven);
    assert!(proved.proof.why.as_deref().is_some_and(|why| {
        why.contains("the renderer's stack dashboard is not the one generated")
    }));
    let listed = crate::automations::listed(&ctx).await.map(|report| {
        report
            .automations
            .into_iter()
            .find(|one| one.kind == AutomationKind::Metrics)
            .map(|one| one.proof.state)
    });
    assert_eq!(listed.ok().flatten(), Some(ProofState::Unproven));
}

#[tokio::test]
async fn a_renderer_refusing_to_say_what_it_holds_leaves_the_pipeline_unproven_and_why() {
    let (_project, ctx, _) = rendering(
        "metrics-rendered-refused",
        vec![(DASHBOARDS, refused(Kind::Refused))],
        true,
    );

    let proved = shown(&ctx, MetricsAction::Prove)
        .await
        .unwrap_or_else(|| unreachable!());

    assert_eq!(proved.proof.state, ProofState::Unproven);
    assert!(
        proved
            .proof
            .why
            .as_deref()
            .is_some_and(|why| why.contains("the renderer could not be asked"))
    );
    assert_eq!(
        proved.renderer.map(|renderer| renderer.drifted),
        Some(Vec::new())
    );
}

#[tokio::test]
async fn a_renderer_holding_no_key_is_named_but_not_asked() {
    let (_project, ctx, http) = rendering(
        "metrics-rendered-unkeyed",
        vec![(DASHBOARDS, answered(&Vec::<Dashboard>::new()))],
        false,
    );

    let proved = shown(&ctx, MetricsAction::Prove)
        .await
        .unwrap_or_else(|| unreachable!());

    assert_eq!(
        proved.renderer.map(|renderer| renderer.service),
        Some(RENDERER.to_owned())
    );
    assert!(
        http.requests()
            .iter()
            .all(|request| !request.url.ends_with(DASHBOARDS))
    );
}

#[tokio::test]
async fn regenerating_provisions_the_renderer_whole_with_a_key_kept_as_its_digest() {
    let (_project, ctx, http) = rendering(
        "metrics-rendered-provisioned",
        vec![
            (PROVISION, answered(&Handed::Changed)),
            (DASHBOARDS, answered(&Vec::<Dashboard>::new())),
        ],
        true,
    );

    let regenerated = shown(&ctx, MetricsAction::Regenerate).await;

    assert!(regenerated.is_some());
    assert_eq!(asked_at(&http.requests(), PROVISION).len(), 1);
    let keyed = renderer::at(&ctx)
        .and_then(|path| crate::settings::kept::read::<Keyed>(&path).ok())
        .unwrap_or_default();
    assert!(keyed.key.is_some());
    assert_eq!(
        keyed.address,
        Some(format!("https://lemonfiber.example:8471{QUERY}"))
    );
}

#[tokio::test]
async fn a_scrape_that_changes_the_dashboards_hands_them_to_the_renderer_and_the_next_does_not() {
    let (_project, ctx, http) = rendering(
        "metrics-rendered-followed",
        vec![
            (PROVISION, answered(&Handed::Changed)),
            (DASHBOARDS, answered(&Vec::<Dashboard>::new())),
        ],
        true,
    );
    assert!(shown(&ctx, MetricsAction::Regenerate).await.is_some());
    assert_eq!(provisioned(&http), 1);
    let kept = store::at(&ctx).unwrap_or_else(|| unreachable!());
    let mut open = store::Open::default();

    woken(&ctx, Some(&kept), &mut open).await;
    assert_eq!(provisioned(&http), 2);

    woken(&ctx, Some(&kept), &mut open).await;
    assert_eq!(provisioned(&http), 2);
}

/// Each time the renderer was asked to be provisioned over `http`.
fn provisioned(http: &Fake) -> usize {
    asked_at(&http.requests(), PROVISION).len()
}

#[tokio::test]
async fn a_renderer_that_refuses_is_asked_again_only_once_the_dashboards_change_or_on_regenerating()
{
    let (_project, ctx, http) = rendering(
        "metrics-rendered-refusing",
        vec![
            (PROVISION, refused(Kind::Refused)),
            (DASHBOARDS, answered(&Vec::<Dashboard>::new())),
        ],
        true,
    );
    assert!(shown(&ctx, MetricsAction::Regenerate).await.is_some());
    let kept = store::at(&ctx).unwrap_or_else(|| unreachable!());
    let mut open = store::Open::default();
    let asked = provisioned(&http);
    woken(&ctx, Some(&kept), &mut open).await;
    assert_eq!(provisioned(&http), asked + 1);
    woken(&ctx, Some(&kept), &mut open).await;
    woken(&ctx, Some(&kept), &mut open).await;
    assert_eq!(provisioned(&http), asked + 1);

    let later = Fake::by_path(vec![
        (
            ":49153/metrics",
            Answer::reply(200, "sonarr_up{zone=\"a\"} 1\nsonarr_up{zone=\"b\"} 1\n"),
        ),
        (PROVISION, refused(Kind::Refused)),
        (DASHBOARDS, answered(&Vec::<Dashboard>::new())),
    ]);
    let ctx = ctx.with_http(later.clone());
    woken(&ctx, Some(&kept), &mut open).await;
    woken(&ctx, Some(&kept), &mut open).await;
    assert_eq!(provisioned(&later), 1);

    assert!(shown(&ctx, MetricsAction::Regenerate).await.is_some());
    assert_eq!(provisioned(&later), 2);
}
