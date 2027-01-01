use std::sync::Arc;

use lemonfiber_contract::capabilities::request::intake;
use lemonfiber_contract::wire;
use lemonfiber_fixtures::http::{Answer, Fake};

use super::{UNASKED, seed_arrivals, through_the_gate};
use crate::app::Ctx;
use crate::plugin::Installed;
use crate::ports::media::Kind;
use crate::ports::service::{Arrivals, Endpoint, LeftOff, RegisteredTarget};
use crate::seed::{State, Wiring};
use crate::test_support::CONTRACTED_REQUESTS;
use crate::test_support::egress::{fillers, ran, recorded};
use crate::test_support::media::refused;

/// Where the request service's adapter is asked `operation`.
fn path(operation: &str) -> &'static str {
    Box::leak(
        lemonfiber_contract::path(intake::CAPABILITY, intake::MAJOR, operation).into_boxed_str(),
    )
}

/// `value` as an adapter answers it.
fn answered<T: serde::Serialize>(value: &T) -> Answer {
    Answer::reply(200, serde_json::to_string(value).unwrap_or_default())
}

/// The plugin bringing the request service, speaking `request.intake` over its contract.
fn intake() -> Installed {
    crate::test_support::contracted("intake", CONTRACTED_REQUESTS, intake::CAPABILITY)
}

/// A curator the request service holds under `id`, at `at`.
fn target(id: &str, at: Endpoint, kind: Kind) -> RegisteredTarget {
    RegisteredTarget {
        id: id.to_owned(),
        at,
        key: format!("key-of-{id}"),
        kind,
    }
}

/// Lemonfiber's own two curators and three it did not hand over: one at an address of its
/// own, one at the gate's route for the other kind, and one at the gate's own address.
fn held() -> Vec<RegisteredTarget> {
    let at = |host: &str| Endpoint {
        host: host.to_owned(),
        port: 7878,
        base: String::new(),
    };
    vec![
        target("films", through_the_gate("movies"), Kind::Movies),
        target("series", through_the_gate("tv"), Kind::Tv),
        target("somebodys", at("radarr"), Kind::Movies),
        target("crossed", through_the_gate("tv"), Kind::Movies),
        target("unrouted", at("request-gate"), Kind::Tv),
    ]
}

/// A request service set up as `initialized` says, holding [`held`], and answering each
/// ask to follow what arrives as `followed` does, in turn.
fn answering(initialized: bool, followed: Vec<Answer>) -> Arc<Fake> {
    Fake::by_path_in_turn(vec![
        (path("initialized"), vec![answered(&initialized)]),
        (path("fulfilment_targets"), vec![answered(&held())]),
        (path("follow_arrivals"), followed),
    ])
}

/// A machine with the request service's plugin recorded and keyed, answering as `http`
/// does.
fn machine(name: &str, http: &Arc<Fake>) -> Ctx {
    recorded(
        name,
        intake(),
        CONTRACTED_REQUESTS,
        Arc::clone(http),
        ran(),
        true,
    )
}

/// What one pass came to on `ctx`: each line's connection and state.
async fn seeded(ctx: &Ctx) -> Vec<(String, State)> {
    seed_arrivals(ctx, &fillers(ctx, &[intake()]))
        .await
        .into_iter()
        .map(
            |Wiring {
                 connection, state, ..
             }| (connection, state),
        )
        .collect()
}

/// What the adapter was handed with each ask to follow what arrives: the ids of the
/// curators, and what was heard.
fn handed(http: &Fake) -> Vec<(Vec<String>, Vec<String>)> {
    #[derive(serde::Deserialize)]
    struct Told {
        ours: Vec<RegisteredTarget>,
        heard: Vec<String>,
    }
    http.requests()
        .into_iter()
        .filter(|one| one.url.ends_with(path("follow_arrivals")))
        .filter_map(|one| serde_json::from_str::<Told>(one.body.as_deref()?).ok())
        .map(|told| {
            (
                told.ours.into_iter().map(|one| one.id).collect(),
                told.heard,
            )
        })
        .collect()
}

/// What the operator knows the request service as.
fn called() -> String {
    format!("{CONTRACTED_REQUESTS} the stand-in")
}

/// The line on everything the request service follows, resting in `state`.
fn whole(state: State) -> Vec<(String, State)> {
    vec![(format!("What arrives, seen by {}", called()), state)]
}

/// `words`, each owned.
fn owned(words: &[&str]) -> Vec<String> {
    words.iter().map(|one| (*one).to_owned()).collect()
}

/// The page people sign in on, as the request service names it.
const PAGE: &str = "the page people sign in on";

/// An answer naming [`PAGE`] beside one library switched on and one left off.
fn everything() -> Arrivals {
    Arrivals {
        on: owned(&["Films"]),
        left: vec![LeftOff {
            name: "Kids".to_owned(),
            why: "somebody switched it off".to_owned(),
        }],
        besides: owned(&[PAGE]),
    }
}

/// The lines [`everything`] comes to, with `on` switched on.
fn every_line(on: &[&str]) -> Vec<(String, State)> {
    let seen = |name: &str| format!("What arrives in {name}, seen by {}", called());
    on.iter()
        .map(|name| (seen(name), State::Wired))
        .chain([
            (
                seen("Kids"),
                State::LeftOff {
                    reason: "somebody switched it off".to_owned(),
                },
            ),
            (format!("Switched on at {}: {PAGE}", called()), State::Wired),
        ])
        .collect()
}

#[tokio::test(start_paused = true)]
async fn only_the_curators_at_the_gates_route_for_their_kind_are_named_as_lemonfibers_own() {
    let http = answering(true, vec![answered(&Arrivals::default())]);
    let ctx = machine("arrivals-ours", &http);

    let lines = seeded(&ctx).await;

    assert_eq!(lines, whole(State::AlreadyWired));
    assert_eq!(
        handed(&http),
        vec![(owned(&["films", "series"]), Vec::new())]
    );
}

#[tokio::test(start_paused = true)]
async fn all_of_it_is_said_and_the_service_told_that_what_else_it_switched_on_was() {
    let later = Arrivals {
        on: owned(&["Series"]),
        ..Arrivals::default()
    };
    let http = answering(true, vec![answered(&everything()), answered(&later)]);
    let ctx = machine("arrivals-said", &http);

    let lines = seeded(&ctx).await;

    assert_eq!(lines, every_line(&["Films", "Series"]));
    let ours = owned(&["films", "series"]);
    assert_eq!(
        handed(&http),
        vec![(ours.clone(), Vec::new()), (ours, owned(&[PAGE]))]
    );
}

#[tokio::test(start_paused = true)]
async fn a_service_that_does_not_take_what_was_said_leaves_the_pass_as_it_was() {
    let http = answering(true, vec![answered(&everything()), Answer::reply(503, "")]);
    let ctx = machine("arrivals-unheard", &http);

    assert_eq!(seeded(&ctx).await, every_line(&["Films"]));
}

#[tokio::test(start_paused = true)]
async fn a_service_that_refuses_is_said_to_and_one_not_set_up_is_not_asked() {
    let refusing = answering(true, vec![Answer::reply(500, "")]);
    let ctx = machine("arrivals-refused", &refusing);
    let lines = seeded(&ctx).await;
    assert!(
        matches!(
            lines.as_slice(),
            [(_, State::Failed { .. } | State::Skipped { .. })]
        ),
        "{lines:?}"
    );

    let fresh = answering(false, Vec::new());
    let ctx = machine("arrivals-fresh", &fresh);
    assert!(seeded(&ctx).await.is_empty());
    assert!(handed(&fresh).is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_adapter_that_does_not_follow_arrivals_is_one_settled_line_saying_so() {
    let http = answering(true, vec![refused(wire::Kind::Unsupported)]);
    let ctx = machine("arrivals-unsupported", &http);

    let lines = seeded(&ctx).await;

    let [(connection, state)] = lines.as_slice() else {
        unreachable!("one line: {lines:?}");
    };
    assert_eq!(connection, &format!("What arrives, seen by {}", called()));
    assert!(
        matches!(state, State::Unmatched { reason } if reason.contains("does not offer this")),
        "{state:?}"
    );
    assert!(state.is_settled());
    assert_eq!(handed(&http).len(), 1);
    assert!(
        intake()
            .services
            .iter()
            .all(|one| one.speaks == ["request.intake@1"])
    );
}

#[tokio::test(start_paused = true)]
async fn a_rehearsal_asks_nothing_that_would_switch_a_library_on() {
    let http = answering(true, Vec::new());
    let mut ctx = machine("arrivals-rehearsed", &http);
    ctx.dry_run = true;

    assert_eq!(
        seeded(&ctx).await,
        whole(State::Skipped {
            reason: UNASKED.to_owned(),
        })
    );
    assert!(handed(&http).is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_stack_without_a_request_service_or_with_one_that_cannot_be_asked_says_nothing() {
    let http = Fake::silent();
    let ctx = machine("arrivals-nobody", &http);
    assert!(seed_arrivals(&ctx, &fillers(&ctx, &[])).await.is_empty());

    let unkeyed = recorded(
        "arrivals-unkeyed",
        intake(),
        CONTRACTED_REQUESTS,
        Arc::clone(&http),
        ran(),
        false,
    );
    assert!(seeded(&unkeyed).await.is_empty());
    assert!(http.requests().is_empty());
}
