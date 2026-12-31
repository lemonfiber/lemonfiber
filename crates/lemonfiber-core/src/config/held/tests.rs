use lemonfiber_fixtures::scratch::Scratch;

use super::{shared_elsewhere, shared_still, Hold};

/// Two readers that look at the same moment do not take each other for a command, and a command
/// is seen however often it is looked for.
#[test]
fn a_reader_meeting_another_reader_sees_no_command() {
    let scratch = Scratch::new("held-readers");
    let at = scratch.join("made.lock");
    assert!(!shared_elsewhere(&at), "no command ever held it");

    let other = Hold::tried(&at);
    assert!(other.is_some(), "the other reader looks first");
    assert!(!shared_still(&at, || drop(other)));

    let command = Hold::shared(&at);
    assert!(command.is_some());
    assert!(shared_still(&at, || ()));
    assert!(shared_elsewhere(&at));
    drop(command);
    assert!(!shared_elsewhere(&at));
}
