use lemonfiber_core::model::{FirstStart, Unclaimed};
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

    assert!(said.contains("Claimed as it first started:"), "{said}");
    assert!(said.contains("trackarr claimed"), "{said}");
    assert!(
        said.contains(
            "trackarr was stopped again with each service started with it, since nothing \
             claimed it through trackarr-adapter: nobody holds it. The next start of a form \
             holding it claims it again."
        ),
        "{said}"
    );
}
