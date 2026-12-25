use super::unchecked;
use crate::seed::{State, Wiring};

/// A wiring of the part named `answering` that came to `state`.
fn came_to(state: State) -> Wiring {
    Wiring::settled("Answering claimed".to_owned(), state)
}

#[test]
fn a_part_skipped_or_unmatched_on_its_record_is_said_unchecked_with_why() {
    for state in [
        State::Skipped {
            reason: "it did not answer".to_owned(),
        },
        State::Unmatched {
            reason: "it did not answer".to_owned(),
        },
    ] {
        let said = unchecked("Answering", came_to(state));

        assert!(
            matches!(&said.state, State::Failed { detail }
                if detail.starts_with("who holds Answering could not be checked")
                    && detail.ends_with(": it did not answer")),
            "{said:?}"
        );
    }
}

#[test]
fn a_part_that_settled_is_said_as_it_settled() {
    let said = unchecked("Answering", came_to(State::AlreadyWired));

    assert_eq!(said.state, State::AlreadyWired);
}
