//! Which commands are carried out without what `dispatch` settles about a stack first.

use super::every_verdict;
use crate::app::command::Surfacing;
use crate::app::rehearsal::unsettled;
use crate::app::Command;

/// Only what needs no stack, and what the web surface asks for itself, is carried out
/// without what `dispatch` settles about a stack first.
#[test]
fn only_what_needs_no_stack_skips_the_settling() {
    let skipping: Vec<String> = every_verdict()
        .into_iter()
        .filter(|(command, _)| unsettled(command))
        .map(|(command, _)| format!("{command:?}"))
        .collect();
    assert!(
        skipping.iter().all(|named| named.starts_with("Authoring(")
            || named.starts_with("Admission(")
            || named.starts_with("Surface(")),
        "{skipping:?}"
    );
    assert_eq!(skipping.len(), 20, "{skipping:?}");
}

/// A read a stream polls settles nothing, and is asked as the route asking it is.
#[test]
fn a_polled_read_settles_nothing_and_is_asked_as_its_route_is() {
    for polled in crate::app::command::polling::tests::every_polled() {
        let route = polled.clone().twin();
        let polling = Command::Surface(Surfacing::Polled(polled));
        assert!(unsettled(&polling), "{polling:?}");
        assert!(!unsettled(&route), "{route:?}");
        let (poll, read) = (polling.asked(), route.asked());
        assert!(
            poll.named == read.named
                && poll.rehearsal == read.rehearsal
                && poll.disturbs == read.disturbs
                && poll.answers == read.answers,
            "{polling:?}"
        );
    }
}
