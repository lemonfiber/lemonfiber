use super::telling::{said, tell_the_household, wanted_telling, TELLING};
use super::{wire_request_source, Carried};
use crate::baseline::Baseline;
use crate::instant::Instant;
use crate::ports::service::{IdentitySource, Occasion, Protocol, Telling};
use crate::seed::drift::{intent, Intent, Observed};
use crate::seed::report::NOT_ANSWERING;
use crate::seed::State;
use crate::test_support::requests::{answered, intake, refusing, taken, REQUESTS};
use lemonfiber_contract::capabilities::request::intake as contract;
use lemonfiber_fixtures::http::{Answer, Fake};
use std::sync::Arc;

/// A telling that is on, but not for the occasions lemonfiber would choose.
fn some() -> Answer {
    holding(true, &[Occasion::Arrived])
}

/// What the request service answers holding a telling, on where `enabled` says, for
/// `occasions`.
fn holding(enabled: bool, occasions: &[Occasion]) -> Answer {
    answered(&Telling {
        enabled,
        occasions: occasions.iter().copied().collect(),
        others: false,
    })
}

/// The request service over its contract, holding what `held` answers and taking a
/// write as `told` answers, so these read the request this product actually sends rather
/// than a second description of it.
fn service(held: Answer, told: Answer) -> (contract::Adapter, Arc<Fake>) {
    let http = Fake::by_path(vec![(intake("telling"), held), (intake("tell"), told)]);
    (contract::Adapter(REQUESTS.contracted(http.clone())), http)
}

/// A baseline holding one value for the telling.
fn recorded(value: &str, adopted: bool) -> Baseline {
    let mut baseline = Baseline::new();
    if adopted {
        baseline.adopt(
            "seerr",
            TELLING,
            value,
            Instant::from_seconds(1_787_875_200),
        );
    } else {
        baseline.record(
            "seerr",
            TELLING,
            value,
            Instant::from_seconds(1_787_875_200),
        );
    }
    baseline
}

async fn against(request_service: &contract::Adapter, baseline: &Baseline) -> State {
    tell_the_household(request_service, baseline.entry("seerr", TELLING), false)
        .await
        .0
}

/// The same comparison over the same service, asked what the pass would do rather
/// than asked to do it.
async fn would(request_service: &contract::Adapter, baseline: &Baseline) -> State {
    tell_the_household(request_service, baseline.entry("seerr", TELLING), true)
        .await
        .0
}

/// Whether the service was asked to change anything.
fn written_to(http: &Fake) -> bool {
    http.requests()
        .iter()
        .any(|asked| asked.url.ends_with(intake("tell")))
}

#[tokio::test]
async fn a_service_holding_what_was_wanted_is_left_exactly_as_it_is() {
    let held = answered(&wanted_telling());
    let (request_service, http) = service(held, taken());

    let state = against(&request_service, &recorded(&said(&wanted_telling()), false)).await;

    assert_eq!(state, State::AlreadyWired);
    assert!(!written_to(&http), "a correct value was written again");
}

#[tokio::test]
async fn lemonfibers_own_value_behind_its_intent_is_reported_rather_than_rewritten() {
    // The baseline and the service agree; it is lemonfiber that has moved on.
    let (request_service, http) = service(some(), taken());

    let state = against(&request_service, &recorded("on:8", false)).await;

    assert_eq!(state, State::Stale);
    assert!(!written_to(&http), "a value nobody edited was overwritten");
}

#[tokio::test]
async fn both_sides_moved_is_put_to_the_operator_rather_than_settled() {
    // The baseline matches neither what the service holds nor what is wanted.
    let (request_service, http) = service(some(), taken());

    let state = against(&request_service, &recorded("on:2", false)).await;

    assert!(
        matches!(&state, State::Conflicted { yours, ours }
            if yours.as_deref() == Some("on:8") && ours == &said(&wanted_telling())),
        "{state:?}"
    );
    assert!(!written_to(&http), "a conflict was resolved by writing");
}

#[tokio::test]
async fn a_value_the_operator_had_adopted_stays_theirs() {
    let (request_service, http) = service(some(), taken());

    let state = against(&request_service, &recorded("on:8", true)).await;

    assert_eq!(state, State::Adopted);
    assert!(!written_to(&http));
}

#[tokio::test]
async fn a_value_set_before_lemonfiber_ever_ran_is_taken_on_rather_than_flagged() {
    // Something is set, and lemonfiber never wrote it: theirs, pre-existing.
    let (request_service, http) = service(some(), taken());

    let state = against(&request_service, &Baseline::new()).await;

    assert_eq!(state, State::Unmanaged);
    assert!(!written_to(&http), "a pre-existing value was overwritten");
}

#[tokio::test]
async fn a_service_that_will_not_answer_is_reported_rather_than_guessed_at() {
    let (request_service, http) = service(Answer::Silent, taken());

    let state = against(&request_service, &Baseline::new()).await;

    assert!(matches!(state, State::Skipped { .. }), "{state:?}");
    assert!(
        !written_to(&http),
        "a service that would not answer was written to anyway"
    );
}

/// A write that does not land is reported, not assumed.
///
/// The household hears nothing either way; the difference is whether the operator
/// is told. A pass that reported `Wired` on a refused write would leave them
/// believing the loop closes.
#[tokio::test]
async fn a_write_the_service_refuses_is_reported_in_its_own_words() {
    let (request_service, _) = service(holding(false, &[]), refusing());

    let state = against(&request_service, &Baseline::new()).await;

    assert!(
        matches!(state, State::Failed { .. } | State::Skipped { .. }),
        "a refused write was not reported: {state:?}"
    );
}

/// A rehearsal says what the household hears now and what it would be signed up
/// for, and signs them up for nothing.
///
/// Both halves are the answer to the question that was asked. A report naming only
/// the connection would leave the operator deciding about a phrase; what they are
/// actually deciding about is that nobody in the house hears anything today and
/// that a real run would have the service write to them on every occasion
/// lemonfiber sends on. And the write is the one thing a question must not make: a
/// household that started being told because somebody asked what would happen was
/// told by the asking, and there is no undoing a notification that has gone out.
#[tokio::test]
async fn a_rehearsed_telling_says_what_is_set_now_and_sets_nothing() {
    // A service nobody has configured, with nothing recorded against it — the one
    // case that is a connection to make rather than somebody's own choice to leave
    // alone, and so the only one with anything to report in the other tense.
    let (request_service, http) = service(holding(false, &[]), taken());

    let state = would(&request_service, &Baseline::new()).await;

    assert_eq!(
        state,
        State::WouldWire {
            yours: Some("off:0".to_owned()),
            ours: Some(said(&wanted_telling())),
        }
    );
    assert!(
        !written_to(&http),
        "a question about the household told the household"
    );
}

/// The states above are the shared policy, not a second opinion about it.
///
/// This maps the observation straight to a state rather than going through
/// `intent`, because one of `intent`'s outcomes cannot arise here and an arm
/// nothing reaches is an arm nothing checks. The correspondence is asserted
/// instead, so the two cannot drift apart in silence.
#[test]
fn every_state_here_is_the_one_the_shared_policy_asks_for() {
    let paired = [
        (Observed::Absent, Intent::Wire),
        (Observed::Present, Intent::Leave),
        (Observed::Drifted, Intent::Preserve),
        (Observed::Stale, Intent::Update),
        (Observed::Conflicted, Intent::Ask),
        (Observed::Adopted, Intent::Keep),
        (Observed::Unmanaged, Intent::Adopt),
    ];
    for (observed, expected) in paired {
        assert_eq!(
            intent(observed),
            expected,
            "the telling treats {observed:?} as {expected:?}, and the shared policy \
             no longer agrees"
        );
    }
}

#[test]
fn each_occasion_is_recorded_under_its_own_code() {
    use crate::ports::service::{Occasion, Telling};
    let one = |occasion| Telling {
        enabled: true,
        occasions: [occasion].into(),
        others: false,
    };
    let codes: Vec<String> = Occasion::ALL
        .into_iter()
        .map(|occasion| said(&one(occasion)))
        .collect();
    assert_eq!(codes, ["on:2", "on:4", "on:8", "on:16", "on:64", "on:128"]);
    assert_eq!(said(&wanted_telling()), "on:222");
    let with_others = Telling {
        others: true,
        ..wanted_telling()
    };
    assert_eq!(said(&with_others), "on:222+");
    assert_eq!(said(&Telling::default()), "off:0");
}

/// A request service answering its first-run reads in turn from `initialised`, and
/// what it was asked.
async fn identified(initialised: Vec<Answer>) -> (State, Arc<Fake>) {
    let http = Fake::by_path_in_turn(vec![
        (intake("establish"), vec![taken()]),
        (intake("initialized"), initialised),
        (intake("configure_identity"), vec![taken()]),
    ]);
    let request_service = contract::Adapter(REQUESTS.contracted(http.clone()));
    let source = IdentitySource {
        at: "http://jellyfin:8096".to_owned(),
        protocol: Protocol("jellyfin".to_owned()),
        credential: None,
        members_sign_in: true,
    };
    let wiring = wire_request_source(&request_service, &source, &Carried(None), false).await;
    (wiring.state, http)
}

/// The paths the request service was asked at, in order.
fn asked(http: &Fake) -> Vec<String> {
    http.requests().iter().map(|one| one.url.clone()).collect()
}

/// A request service that does not say whether it is set up is left for a later run,
/// and never set up blind.
#[tokio::test]
async fn a_request_service_that_does_not_say_whether_it_is_set_up_is_left_as_it_is() {
    let (state, http) = identified(vec![Answer::Silent]).await;

    assert_eq!(
        state,
        State::Skipped {
            reason: NOT_ANSWERING.to_owned()
        }
    );
    assert!(
        !asked(&http)
            .iter()
            .any(|url| url.ends_with(intake("configure_identity"))),
        "{:?}",
        asked(&http)
    );
}

/// A setup the request service took but does not then report finished is left for a
/// later run rather than counted done.
#[tokio::test]
async fn a_setup_the_request_service_does_not_report_back_is_not_counted_done() {
    let (state, http) = identified(vec![answered(&false), Answer::Silent]).await;

    assert_eq!(
        state,
        State::Skipped {
            reason: NOT_ANSWERING.to_owned()
        }
    );
    assert_eq!(
        asked(&http)
            .iter()
            .filter(|url| url.ends_with(intake("configure_identity")))
            .count(),
        1
    );
}
