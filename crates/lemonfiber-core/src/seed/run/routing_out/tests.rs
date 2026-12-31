use std::collections::BTreeMap;
use std::sync::Arc;

use lemonfiber_contract::capabilities::request::intake;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Recording;

use super::{routed_out, seed_route_out, CONNECTION};
use crate::app::Ctx;
use crate::journal::Kind;
use crate::plugin::Installed;
use crate::ports::service::RouteOut;
use crate::seed::run::restarting::owed;
use crate::seed::State;
use crate::test_support::egress::{fillers, ran, recorded, restarts};
use crate::test_support::CONTRACTED_REQUESTS;

/// Where the request service's adapter is asked `operation`.
fn path(operation: &str) -> &'static str {
    Box::leak(
        lemonfiber_contract::path(intake::CAPABILITY, intake::MAJOR, operation).into_boxed_str(),
    )
}

/// The plugin bringing the request service, speaking `request.intake` over its contract.
fn intake() -> Installed {
    crate::test_support::contracted("intake", CONTRACTED_REQUESTS, intake::CAPABILITY)
}

/// The way out of the machine the request service is to be handed.
fn wanted() -> RouteOut {
    RouteOut {
        proxy: Some(crate::egress::proxy(&crate::egress::of(
            CONTRACTED_REQUESTS,
        ))),
        carried: ["api.themoviedb.org".to_owned()].into(),
        direct: [crate::egress::of(CONTRACTED_REQUESTS), "plex.tv".to_owned()].into(),
    }
}

/// [`wanted`], under the request service's id.
fn routes() -> BTreeMap<String, RouteOut> {
    BTreeMap::from([(CONTRACTED_REQUESTS.to_owned(), wanted())])
}

/// An adapter saying its upstream holds `held`, answering a route it is handed with
/// `written`, and saying its upstream answers.
fn answering(held: &RouteOut, written: Answer) -> Arc<Fake> {
    Fake::by_path(vec![
        (
            path("route_out"),
            Answer::reply(200, serde_json::to_string(held).unwrap_or_default()),
        ),
        (path("set_route_out"), written),
        ("/lemonfiber/adapter/v1/ready", Answer::reply(200, "true")),
    ])
}

/// A machine with the request service's plugin recorded and keyed, answering as `http`
/// does and running programs as `runner` does.
fn machine(name: &str, http: Arc<Fake>, runner: Arc<Recording>) -> Ctx {
    recorded(name, intake(), CONTRACTED_REQUESTS, http, runner, true)
}

/// Every route the adapter was handed.
fn handed(http: &Fake) -> Vec<RouteOut> {
    #[derive(serde::Deserialize)]
    struct Told {
        route: RouteOut,
    }
    http.requests()
        .into_iter()
        .filter(|one| one.url.ends_with(path("set_route_out")))
        .filter_map(|one| serde_json::from_str::<Told>(one.body.as_deref()?).ok())
        .map(|told| told.route)
        .collect()
}

/// Every change `ctx`'s journal holds.
fn journalled(ctx: &Ctx) -> Vec<Kind> {
    crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .map(|journal| {
            journal
                .changes()
                .iter()
                .map(|change| change.kind.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// What handing the request service [`routes`] came to on `ctx`.
async fn seeded(ctx: &Ctx) -> Option<State> {
    routed_out(ctx, &fillers(ctx, &[intake()]), &routes())
        .await
        .map(|wiring| {
            assert_eq!(wiring.connection, CONNECTION);
            wiring.state
        })
}

#[tokio::test(start_paused = true)]
async fn a_route_the_service_already_holds_is_not_handed_again() {
    let (http, runner) = (answering(&wanted(), Answer::reply(204, "")), ran());
    let ctx = machine("route-out-held", Arc::clone(&http), Arc::clone(&runner));

    assert_eq!(seeded(&ctx).await, Some(State::AlreadyWired));
    assert!(handed(&http).is_empty());
    assert_eq!(restarts(&runner), 0);
    assert!(journalled(&ctx).is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_route_that_differs_is_journalled_handed_and_the_service_started_again() {
    let (http, runner) = (
        answering(&RouteOut::default(), Answer::reply(204, "")),
        ran(),
    );
    let ctx = machine("route-out-handed", Arc::clone(&http), Arc::clone(&runner));

    let state = seeded(&ctx).await;

    assert_eq!(
        state,
        Some(State::Restarted {
            service: CONTRACTED_REQUESTS.to_owned(),
            left: None,
        })
    );
    assert_eq!(handed(&http), vec![wanted()]);
    assert_eq!(restarts(&runner), 1);
    let kept = journalled(&ctx);
    assert!(kept.contains(&Kind::RoutedOut {
        service: CONTRACTED_REQUESTS.to_owned(),
        previous: RouteOut::default(),
        current: wanted(),
    }));
    assert!(kept.contains(&Kind::Restarted {
        service: CONTRACTED_REQUESTS.to_owned()
    }));
}

/// The service answers the route it was handed whether or not it started again to take it,
/// so one whose restart failed is handed it again and started, once.
#[tokio::test(start_paused = true)]
async fn a_service_not_started_again_is_started_by_the_next_pass() {
    let (http, runner) = (answering(&wanted(), Answer::reply(204, "")), ran());
    let mut ctx = machine("route-out-owed", Arc::clone(&http), Arc::clone(&runner));
    assert!(owed::noted(&ctx, CONTRACTED_REQUESTS).is_ok());

    ctx.dry_run = true;
    assert!(matches!(seeded(&ctx).await, Some(State::WouldWire { .. })));
    ctx.dry_run = false;
    let again = seeded(&ctx).await;

    assert!(matches!(again, Some(State::Restarted { .. })), "{again:?}");
    assert_eq!(seeded(&ctx).await, Some(State::AlreadyWired));
    assert_eq!((handed(&http).len(), restarts(&runner)), (1, 1));

    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::OWED_RESTARTS);
    assert!(at.is_some_and(|at| std::fs::write(at, "not a record").is_ok()));
    let untold = seeded(&ctx).await;
    assert!(matches!(untold, Some(State::Failed { .. })), "{untold:?}");
}

#[tokio::test(start_paused = true)]
async fn a_rehearsal_asks_the_route_alone_and_names_what_it_would_hand() {
    let (http, runner) = (
        answering(&RouteOut::default(), Answer::reply(204, "")),
        ran(),
    );
    let mut ctx = machine(
        "route-out-rehearsed",
        Arc::clone(&http),
        Arc::clone(&runner),
    );
    ctx.dry_run = true;

    let state = seeded(&ctx).await;

    assert!(
        matches!(&state, Some(State::WouldWire { yours: Some(yours), ours: Some(ours) })
            if *yours == crate::egress::said(&RouteOut::default())
                && ours.starts_with(&crate::egress::said(&wanted()))
                && ours.ends_with(&format!("{CONTRACTED_REQUESTS} may restart to take it up"))),
        "{state:?}"
    );
    assert!(handed(&http).is_empty());
    assert_eq!(restarts(&runner), 0);
    assert!(journalled(&ctx).is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_service_that_does_not_answer_or_refuses_the_route_is_said_to() {
    let silent = Fake::by_path(vec![(path("route_out"), Answer::reply(500, ""))]);
    let runner = ran();
    let ctx = machine(
        "route-out-unanswered",
        Arc::clone(&silent),
        Arc::clone(&runner),
    );
    assert!(
        matches!(seeded(&ctx).await, Some(State::Failed { .. })),
        "an unanswered read is a failure"
    );
    assert!(handed(&silent).is_empty());

    let refusing = answering(&RouteOut::default(), Answer::reply(500, ""));
    let ctx = machine(
        "route-out-refused",
        Arc::clone(&refusing),
        Arc::clone(&runner),
    );
    let state = seeded(&ctx).await;
    assert!(matches!(&state, Some(State::Failed { .. })), "{state:?}");
    assert_eq!(handed(&refusing), vec![wanted()]);
    assert_eq!(restarts(&runner), 0);
}

#[tokio::test(start_paused = true)]
async fn a_route_nothing_can_journal_is_not_handed() {
    let (http, runner) = (
        answering(&RouteOut::default(), Answer::reply(204, "")),
        ran(),
    );
    let mut ctx = machine(
        "route-out-unjournalled",
        Arc::clone(&http),
        Arc::clone(&runner),
    );
    ctx.settings.env_file = None;

    let state = seeded(&ctx).await;

    assert!(
        matches!(&state, Some(State::Failed { detail })
            if detail.contains("there is nowhere to journal the route")),
        "{state:?}"
    );
    assert!(handed(&http).is_empty());

    let ctx = machine(
        "route-out-unwritable",
        Arc::clone(&http),
        Arc::clone(&runner),
    );
    let journal = crate::app::targets::layout(&ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    let _ = std::fs::create_dir_all(&journal);

    let state = seeded(&ctx).await;

    assert!(
        matches!(&state, Some(State::Failed { detail })
            if detail.contains("the route could not be journalled")),
        "{state:?}"
    );
    assert!(handed(&http).is_empty());
    assert_eq!(restarts(&runner), 0);
}

#[tokio::test(start_paused = true)]
async fn nothing_is_handed_where_no_route_is_written_or_nothing_speaks_the_contract() {
    let (http, runner) = (
        answering(&RouteOut::default(), Answer::reply(204, "")),
        ran(),
    );
    let ctx = machine("route-out-none", Arc::clone(&http), Arc::clone(&runner));

    assert_eq!(
        routed_out(&ctx, &fillers(&ctx, &[intake()]), &BTreeMap::new()).await,
        None
    );
    let mut unspoken = intake();
    for placed in &mut unspoken.services {
        placed.speaks.clear();
    }
    assert_eq!(
        routed_out(&ctx, &fillers(&ctx, &[unspoken]), &routes()).await,
        None
    );
    assert_eq!(seed_route_out(&ctx, &fillers(&ctx, &[])).await, None);
    assert!(http.requests().is_empty());
}
