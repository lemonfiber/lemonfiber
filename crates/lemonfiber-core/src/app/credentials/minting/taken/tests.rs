//! What an adapter's answer says of the secret it presented.

use super::*;

/// The adapter of a service asked who holds it.
fn asking() -> Proof {
    Proof {
        adapter: "reader-adapter".to_owned(),
        running: "reader".to_owned(),
        capability: (claim::CAPABILITY, claim::MAJOR),
        read: Read::Owner,
        afresh: true,
        shared: false,
    }
}

/// An adapter that does not offer the read, which an update of the plugin `behind` may bring.
fn not_offered(behind: Option<&str>) -> Result<Option<Owner>, Failure> {
    Err(Failure::Unsupported {
        service: "reader-adapter".to_owned(),
        detail: "it does not do this".to_owned(),
        behind: behind.map(str::to_owned),
    })
}

#[test]
fn a_read_an_update_may_bring_leaves_the_secret_in_doubt() {
    assert!(matches!(
        judged(not_offered(Some("reader")), &asking()),
        Answer::Unanswered(_)
    ));
}

#[test]
fn a_read_offered_in_no_release_can_never_tell() {
    assert!(matches!(
        judged(not_offered(None), &asking()),
        Answer::Unasked
    ));
}

#[test]
fn a_silent_guard_leaves_the_secret_in_doubt_and_one_that_refuses_it_does_not() {
    let untaken = |silent| {
        guarding(Some(Secured::Untaken {
            why: "it said so".to_owned(),
            silent,
        }))
    };

    assert!(matches!(untaken(true), Answer::Unanswered(_)));
    assert!(matches!(untaken(false), Answer::Refused(_)));
    assert!(matches!(guarding(None), Answer::Taken(None)));
}
