use super::{again, sentence};
use crate::plugin::Grant;

/// A grant of `credential`, of the service of the same name.
fn grant(credential: &str) -> Grant {
    Grant {
        credential: credential.to_owned(),
        owner: crate::plugin::Owner::Service(credential.to_owned()),
        serves: "library.curate".to_owned(),
        asks: None,
        at: None,
    }
}

/// A grant the update gave ends and one it ended comes back; one given since stays where the
/// earlier version asks for it, and one it asks that nobody gave is not given.
#[test]
fn an_undone_update_puts_its_own_grants_back_and_keeps_what_was_given_since() {
    let asked = [
        grant("kept"),
        grant("given"),
        grant("ended"),
        grant("never"),
    ];
    let held = [grant("kept"), grant("given"), grant("unasked")];

    let back = again(&asked, &held, (&[grant("given")], &[grant("ended")]));

    assert_eq!(back, vec![grant("kept"), grant("ended")]);
}

#[test]
fn a_reason_is_said_as_a_sentence() {
    assert_eq!(sentence("what runs"), "What runs");
    assert_eq!(sentence(""), "");
}
