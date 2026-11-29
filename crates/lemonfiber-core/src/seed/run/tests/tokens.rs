//! The request gate's tokens: the request service reaches each curator through the gate,
//! under a token the gate accepts as a hash and lemonfiber keeps no copy of.

use crate::app::gating::PORT;
use crate::ports::digest::sha256;

use super::*;
use crate::ports::service::{
    Endpoint, FulfilmentTarget, QualityProfile, RegisteredFolder, RegisteredTarget, TargetFiling,
};
use crate::test_support::curators::{self, TELEVISION};
use crate::test_support::requests;

/// What the fixed randomness renders to, which is every token minted here.
fn minted() -> String {
    crate::secret::render(&[0xab; crate::secret::SECRET_BYTES])
}

/// A stack with, where `gating`, the request gate: the curator and the request service
/// come in their plugins.
fn stack(gating: bool) -> Vec<lemonfiber_manifest::Service> {
    if gating {
        vec![request_gate()]
    } else {
        Vec::new()
    }
}

/// `services`, written at `project`, with the television curator and the request service
/// moved into their plugins.
fn moved(
    services: Vec<lemonfiber_manifest::Service>,
    project: &std::path::Path,
) -> crate::wiring::Fillers {
    let installed: Vec<_> = TELEVISION
        .installed()
        .into_iter()
        .chain(REQUESTS.installed())
        .collect();
    guarded_beside(services, &installed, project)
}

/// A stack directory, and a gate reaching the curator on its route with the key lemonfiber
/// minted and accepting each of `accepted` there.
fn project(name: &str, accepted: &[&str]) -> (lemonfiber_fixtures::scratch::Scratch, Arc<Gate>) {
    let at = lemonfiber_fixtures::scratch::Scratch::new(name);
    let mut route = gated_route("tv", Some("tv"), MINTED_CURATOR_KEY);
    route.tokens = accepting(accepted);
    (at, Arc::new(Gate::admitting(vec![route])))
}

/// The hash of each of `tokens`, as the gate accepts them.
fn accepting(tokens: &[&str]) -> Vec<String> {
    tokens.iter().map(|token| sha256(token)).collect()
}

/// What `gate` accepts on the curator's route.
fn accepted(gate: &Gate) -> Vec<String> {
    gate.tokens("tv").unwrap_or_default()
}

/// Where the request service reaches the curator: at `host` and `port` under `base`.
fn reached(host: &str, port: u16, base: &str) -> Endpoint {
    Endpoint {
        host: host.to_owned(),
        port,
        base: base.to_owned(),
    }
}

/// The curator as the request service lists it: at `host` and `port` under `base`, with
/// `key`.
fn listed(host: &str, port: u16, base: &str, key: &str) -> Answer {
    requests::answered(&[RegisteredTarget {
        id: "1".to_owned(),
        at: reached(host, port, base),
        key: key.to_owned(),
        kind: crate::ports::media::Kind::Tv,
    }])
}

/// Where the gate answers for the curator.
fn the_gate() -> Endpoint {
    reached("request-gate", PORT, "/tv")
}

/// The curator held at the gate with `key`.
fn at_the_gate(key: &str) -> Answer {
    listed("request-gate", PORT, "/tv", key)
}

/// The request service listing nothing.
fn nothing() -> Answer {
    requests::answered(&Vec::<RegisteredTarget>::new())
}

/// A stack whose curator answers with a profile and a folder, and whose request service
/// lists each of `held` in turn for the curator, answering a registration with `added` and
/// a move with `moved`, and holding the curator at that profile and folder.
fn serving(held: Vec<Answer>, added: Answer, moved: Answer) -> Arc<Fake> {
    filed_at(held, added, moved, &filing(4, "HD-1080p"))
}

/// A target fetching at the profile `id`, named `name`, into the curator's folder.
fn filing(id: u32, name: &str) -> TargetFiling {
    TargetFiling {
        profile: QualityProfile {
            id,
            name: name.to_owned(),
        },
        folder: "/data/media/tv".to_owned(),
    }
}

/// A stack as [`serving`] says, its request service holding the curator at `filing`, and
/// answering a refiling as it answers a move.
fn filed_at(held: Vec<Answer>, added: Answer, moved: Answer, filing: &TargetFiling) -> Arc<Fake> {
    Fake::by_path_in_turn(vec![
        (
            curators::curating(TELEVISION, "quality_profiles"),
            vec![curators::answered(&[QualityProfile {
                id: 4,
                name: "HD-1080p".to_owned(),
            }])],
        ),
        (
            curators::curating(TELEVISION, "root_folders"),
            vec![curators::answered(&[RegisteredFolder {
                id: "1".to_owned(),
                path: "/data/media/tv".to_owned(),
            }])],
        ),
        (requests::intake("fulfilment_targets"), held),
        (
            requests::intake("test_fulfilment_target"),
            vec![requests::taken()],
        ),
        (requests::intake("add_fulfilment_target"), vec![added]),
        (
            requests::intake("fulfilment_target_filing"),
            vec![requests::answered(filing)],
        ),
        (
            requests::intake("refile_fulfilment_target"),
            vec![moved.clone()],
        ),
        (requests::intake("move_fulfilment_target"), vec![moved]),
    ])
}

/// A context over `http` asking the curator, the request service and `gate` under
/// `project`, the curator's minted key kept, with randomness that renders to [`minted`]
/// where `random` and none where not.
fn asking(project: &std::path::Path, gate: &Arc<Gate>, http: &Arc<Fake>, random: bool) -> Ctx {
    let name = project
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or("tokens");
    let bytes = random.then(|| vec![0xab; crate::secret::SECRET_BYTES]);
    let ctx = recorded_ctx(true, bytes, name).with_http(http.clone());
    TELEVISION.minted(&ctx, MINTED_CURATOR_KEY);
    crate::test_support::gated(
        crate::test_support::adapted::asking(ctx, &[TELEVISION, REQUESTS]),
        project,
        gate,
    )
}

/// Seed the request targets of `services` under `project`, beside `gate`, over `http`,
/// with randomness that renders to [`minted`] where `random` and none where not.
async fn seeded(
    services: &[lemonfiber_manifest::Service],
    (project, gate): (&std::path::Path, &Arc<Gate>),
    http: &Arc<Fake>,
    random: bool,
    rehearsing: bool,
) -> Vec<Wiring> {
    let mut ctx = asking(project, gate, http, random);
    ctx.dry_run = rehearsing;
    super::super::seed_fulfilment_targets(&ctx, services, &moved(services.to_vec(), project)).await
}

/// Each target the request service was asked to add, in `http`.
fn added(http: &Fake) -> Vec<FulfilmentTarget> {
    requests::told(&http.requests(), "add_fulfilment_target", "target")
}

/// Where and with what key the request service was asked to move the curator, in `http`.
fn moves(http: &Fake) -> Vec<(Endpoint, String)> {
    let sent = http.requests();
    requests::told::<Endpoint>(&sent, "move_fulfilment_target", "at")
        .into_iter()
        .zip(requests::told::<String>(
            &sent,
            "move_fulfilment_target",
            "key",
        ))
        .collect()
}

/// Whether the request service was asked to change anything, in `http`.
fn written(http: &Fake) -> bool {
    !added(http).is_empty() || !moves(http).is_empty()
}

/// The states the step reports, in order.
fn states(wirings: &[Wiring]) -> Vec<State> {
    wirings.iter().map(|wiring| wiring.state.clone()).collect()
}

/// A stack with the gate hands the request service the curator at the gate, under a token
/// minted for its route, and the gate that token's hash alone.
#[tokio::test]
async fn a_curator_is_handed_over_at_the_gate_under_a_new_token() {
    let (at, gate) = project("tokens-fresh", &[]);
    let http = serving(
        vec![nothing(), nothing(), at_the_gate(&minted())],
        requests::taken(),
        requests::taken(),
    );

    let wirings = seeded(&stack(true), (&at, &gate), &http, true, false).await;

    assert_eq!(states(&wirings), vec![State::Wired]);
    assert_eq!(
        added(&http)
            .into_iter()
            .map(|target| (target.at, target.key))
            .collect::<Vec<_>>(),
        vec![(the_gate(), minted())]
    );
    assert_eq!(accepted(&gate), accepting(&[&minted()]));
}

/// A token the request service holds and the gate accepts is left as it is.
#[tokio::test]
async fn a_token_both_sides_hold_is_left_alone() {
    let (at, gate) = project("tokens-held", &["held"]);
    let http = serving(
        vec![at_the_gate("held")],
        requests::taken(),
        requests::taken(),
    );

    let wirings = seeded(&stack(true), (&at, &gate), &http, true, false).await;

    assert_eq!(states(&wirings), vec![State::AlreadyWired]);
    assert!(!written(&http));
    assert_eq!(accepted(&gate), accepting(&["held"]));
}

/// A curator now answering the route the request service holds its target at, the target
/// still fetching at the profile of the curator before it, has the target fetch at its own
/// and keeps the token and folder both sides hold.
#[tokio::test]
async fn a_target_at_a_profile_the_curator_now_answering_lacks_takes_the_curators() {
    let (at, gate) = project("tokens-refiled", &["held"]);
    let http = filed_at(
        vec![at_the_gate("held")],
        requests::taken(),
        requests::taken(),
        &filing(1, "Any"),
    );

    let wirings = seeded(&stack(true), (&at, &gate), &http, true, false).await;

    assert_eq!(states(&wirings), vec![State::Wired]);
    assert!(moves(&http).is_empty());
    assert_eq!(
        requests::told::<TargetFiling>(&http.requests(), "refile_fulfilment_target", "filing"),
        vec![filing(4, "HD-1080p")]
    );
    assert_eq!(accepted(&gate), accepting(&["held"]));
}

/// A token the gate no longer accepts is replaced in place, and the gate is left
/// accepting the new one alone.
#[tokio::test]
async fn a_token_the_gate_refuses_is_replaced() {
    let (at, gate) = project("tokens-refused", &["other"]);
    let http = serving(
        vec![at_the_gate("stale")],
        requests::taken(),
        requests::taken(),
    );

    let wirings = seeded(&stack(true), (&at, &gate), &http, true, false).await;

    assert_eq!(states(&wirings), vec![State::Wired]);
    assert_eq!(moves(&http), vec![(the_gate(), minted())]);
    assert_eq!(accepted(&gate), accepting(&[&minted()]));
}

/// The curator held at its own address is moved to the gate in place rather than added a
/// second time.
#[tokio::test]
async fn a_curator_held_at_its_own_address_is_moved_to_the_gate() {
    let (at, gate) = project("tokens-moved", &[]);
    let http = serving(
        vec![listed("sonarr", 8989, "", MINTED_CURATOR_KEY)],
        requests::taken(),
        requests::taken(),
    );

    let wirings = seeded(&stack(true), (&at, &gate), &http, true, false).await;

    assert_eq!(states(&wirings), vec![State::Wired]);
    assert_eq!(moves(&http), vec![(the_gate(), minted())]);
    assert!(added(&http).is_empty());
}

/// Removing the gate leaves the request service holding what it held, and says it hands
/// it no curator: nothing but the gate is a way to one.
#[tokio::test]
async fn removing_the_gate_hands_no_curator_over_and_says_so() {
    let (at, gate) = project("tokens-ungated", &[]);
    let http = serving(
        vec![at_the_gate("held")],
        requests::taken(),
        requests::taken(),
    );

    let wirings = seeded(&stack(false), (&at, &gate), &http, true, false).await;

    assert!(
        matches!(states(&wirings).as_slice(), [State::Unmatched { .. }]),
        "{wirings:?}"
    );
    assert!(!written(&http));
}

/// A curator the request service holds at the gate's route under the curator's id is moved
/// to the route for the media it files, not registered a second time.
#[tokio::test]
async fn a_curator_held_at_its_old_route_is_moved_to_the_route_for_its_media() {
    let (at, gate) = project("tokens-old-route", &[]);
    let http = serving(
        vec![
            listed("request-gate", PORT, "/sonarr", "held"),
            listed("request-gate", PORT, "/sonarr", "held"),
            at_the_gate(&minted()),
        ],
        requests::taken(),
        requests::taken(),
    );

    let wirings = seeded(&stack(true), (&at, &gate), &http, true, false).await;

    assert_eq!(states(&wirings), vec![State::Wired]);
    assert_eq!(moves(&http), vec![(the_gate(), minted())]);
    assert!(added(&http).is_empty());
}

/// A rehearsal says where the curator would move, and writes nothing to either side.
#[tokio::test]
async fn a_rehearsal_says_where_and_writes_nothing() {
    for (name, held, expected) in [
        (
            "tokens-would-move",
            listed("sonarr", 8989, "", MINTED_CURATOR_KEY),
            State::WouldWire {
                yours: Some("at sonarr:8989".to_owned()),
                ours: Some("at the request gate".to_owned()),
            },
        ),
        (
            "tokens-would-replace",
            at_the_gate("stale"),
            State::WouldWire {
                yours: None,
                ours: Some("at the request gate".to_owned()),
            },
        ),
    ] {
        let (at, gate) = project(name, &[]);
        let http = serving(vec![held], requests::taken(), requests::taken());

        let wirings = seeded(&stack(true), (&at, &gate), &http, true, true).await;

        assert_eq!(states(&wirings), vec![expected], "{name}");
        assert!(!written(&http), "{name}");
        assert!(accepted(&gate).is_empty(), "{name}");
    }
}

/// A request service that does not take the new token leaves the gate accepting the
/// old one beside it, so nothing that worked stops working.
#[tokio::test]
async fn a_token_the_request_service_refuses_leaves_both_accepted() {
    let (at, gate) = project("tokens-unmoved", &["older"]);
    let http = serving(
        vec![at_the_gate("stale")],
        requests::taken(),
        requests::refusing(),
    );

    let wirings = seeded(&stack(true), (&at, &gate), &http, true, false).await;

    assert!(
        matches!(
            wirings.first().map(|one| &one.state),
            Some(State::Failed { .. })
        ),
        "{wirings:?}"
    );
    assert_eq!(accepted(&gate), accepting(&["older", &minted()]));
}

/// A curator the gate has no route to is not given to the request service at the gate,
/// and the gate is handed no token for it.
#[tokio::test]
async fn a_curator_the_gate_has_no_route_to_is_given_to_nobody() {
    let (at, _) = project("tokens-unrouted", &[]);
    let gate = Arc::new(Gate::default());
    let http = serving(vec![nothing()], requests::taken(), requests::taken());

    let wirings = seeded(&stack(true), (&at, &gate), &http, true, false).await;

    assert_eq!(
        states(&wirings),
        vec![State::Failed {
            detail: "the tokens could not be handed to the request gate: it admits no route \
                     tv"
            .to_owned(),
        }]
    );
    assert!(!written(&http));
    assert!(gate.routes().is_empty());
}

/// Tokens the gate cannot be handed are not given to the request service either.
#[tokio::test]
async fn tokens_that_cannot_be_written_are_given_to_nobody() {
    let (at, _) = project("tokens-unwritable", &[]);
    let gate =
        Arc::new(admitting(&[("tv", Some("tv"), MINTED_CURATOR_KEY)]).refusing(&["admit_tokens"]));
    let http = serving(vec![nothing()], requests::taken(), requests::taken());

    let wirings = seeded(&stack(true), (&at, &gate), &http, true, false).await;

    let detail = wirings
        .first()
        .and_then(|one| match &one.state {
            State::Failed { detail } => Some(detail.clone()),
            _ => None,
        })
        .unwrap_or_default();
    assert!(
        detail.starts_with("the tokens could not be handed to the request gate: "),
        "{detail}"
    );
    assert!(!written(&http));
    assert!(accepted(&gate).is_empty());
}

/// Retiring an old token the gate cannot be told about is said, and the old token
/// stays accepted beside the one the request service holds.
#[tokio::test]
async fn an_old_token_that_cannot_be_retired_is_said() {
    let (at, _) = project("tokens-unretired", &[]);
    let mut route = gated_route("tv", Some("tv"), MINTED_CURATOR_KEY);
    route.tokens = accepting(&["held", "older"]);
    let gate = Arc::new(Gate::admitting(vec![route]).refusing(&["admit_tokens"]));
    let http = serving(
        vec![at_the_gate("held")],
        requests::taken(),
        requests::taken(),
    );
    let ctx = asking(&at, &gate, &http, false);

    let wirings =
        super::super::seed_fulfilment_targets(&ctx, &stack(true), &moved(stack(true), &at)).await;

    assert_eq!(
        wirings
            .iter()
            .map(|one| one.connection.as_str())
            .collect::<Vec<_>>(),
        vec!["Sonarr as a request target", "The request gate's tokens"]
    );
    assert!(
        matches!(
            wirings.get(1).map(|one| &one.state),
            Some(State::Failed { .. })
        ),
        "{wirings:?}"
    );
    assert_eq!(accepted(&gate), accepting(&["held", "older"]));
}

/// With no randomness, no token is minted and nothing is handed over.
#[tokio::test]
async fn without_randomness_no_token_is_minted() {
    let (at, gate) = project("tokens-unrandom", &[]);
    let http = serving(vec![nothing()], requests::taken(), requests::taken());

    let wirings = seeded(&stack(true), (&at, &gate), &http, false, false).await;

    assert_eq!(
        states(&wirings),
        vec![State::Failed {
            detail: "no randomness was available to generate a token".to_owned(),
        }]
    );
    assert!(accepted(&gate).is_empty());
}

/// A route whose credential the gate presents is not the one lemonfiber knows the curator
/// by is handed its tokens alone: the credential it presents is left as it is.
#[tokio::test]
async fn a_route_presenting_a_credential_lemonfiber_does_not_know_keeps_it() {
    let (at, _) = project("tokens-unvouched", &[]);
    let gate = Arc::new(admitting(&[("tv", Some("tv"), "a-key-nobody-wrote")]));
    let http = serving(
        vec![nothing(), nothing(), at_the_gate(&minted())],
        requests::taken(),
        requests::taken(),
    );

    let wirings = seeded(&stack(true), (&at, &gate), &http, true, false).await;

    assert_eq!(states(&wirings), vec![State::Wired]);
    assert_eq!(accepted(&gate), accepting(&[&minted()]));
    assert_eq!(
        gate.routes()
            .into_iter()
            .map(|route| route.credential)
            .collect::<Vec<_>>(),
        vec!["a-key-nobody-wrote".to_owned()]
    );
}
