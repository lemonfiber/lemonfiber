use lemonfiber_core::model::{FirstStart, Unclaimed, Unstopped};
use lemonfiber_core::seed::{State, Wiring};

use super::first;

#[test]
fn a_start_that_first_started_nothing_says_nothing_of_it() {
    assert!(first(&FirstStart::default()).text().is_empty());
}

#[test]
fn each_claim_and_each_part_left_unclaimed_is_said() {
    let said = first(&FirstStart {
        claimed: vec![Wiring::settled(
            "trackarr claimed".to_owned(),
            State::Failed {
                detail: "nobody holds it".to_owned(),
            },
        )],
        unclaimed: vec![Unclaimed {
            service: "trackarr".to_owned(),
            adapter: Some("trackarr-adapter".to_owned()),
            why: "nobody holds it".to_owned(),
        }],
        ..FirstStart::default()
    })
    .text();

    assert!(!said.contains("Claimed as it first started:"), "{said}");
    assert!(!said.contains("trackarr claimed"), "{said}");
    assert!(
        said.contains(
            "trackarr was stopped again, since nothing claimed it through trackarr-adapter: \
             nobody holds it. The next start of a form holding it claims it again."
        ),
        "{said}"
    );
}

#[test]
fn only_a_claim_that_held_is_said_claimed_and_one_somebody_else_holds_is_said_left_running() {
    let wiring = |name: &str, state| Wiring::settled(name.to_owned(), state);
    let said = first(&FirstStart {
        claimed: vec![
            wiring("trackarr claimed", State::Wired),
            wiring(
                "qui claimed",
                State::Refused {
                    reason: "somebody else holds it".to_owned(),
                },
            ),
            wiring(
                "komga claimed",
                State::Skipped {
                    reason: "it did not come up".to_owned(),
                },
            ),
        ],
        ..FirstStart::default()
    })
    .text();

    let claimed = said.find("Claimed as it first started:");
    let theirs = said.find("Held by somebody else, so left running as it is:");
    assert!(claimed.is_some() && theirs.is_some(), "{said}");
    let (claimed, theirs) = (claimed.unwrap_or_default(), theirs.unwrap_or_default());
    let at = |name: &str| said.find(name).unwrap_or_default();
    assert!(
        claimed < at("trackarr claimed") && at("trackarr claimed") < theirs,
        "{said}"
    );
    assert!(theirs < at("qui claimed"), "{said}");
    assert!(!said.contains("komga claimed"), "{said}");
}

#[test]
fn a_part_left_unclaimed_that_could_not_be_stopped_is_never_said_stopped() {
    let said = first(&FirstStart {
        unclaimed: vec![Unclaimed {
            service: "trackarr".to_owned(),
            adapter: None,
            why: "nobody holds it".to_owned(),
        }],
        unstopped: vec![Unstopped {
            service: "trackarr".to_owned(),
            because: "the engine is gone".to_owned(),
        }],
        ..FirstStart::default()
    })
    .text();

    assert!(
        said.contains(
            "trackarr could not be claimed and is still running, since nothing claimed it: \
             nobody holds it."
        ),
        "{said}"
    );
    assert!(!said.contains("trackarr was stopped again"), "{said}");
}
