#[cfg(unix)]
mod led;

use super::reads;
use crate::app::{Command, Viewing, Whom};

/// What a member looks up goes on as a read, and what opens or records something does not.
#[test]
fn what_a_member_looks_up_is_a_read() {
    let member = || "ada".to_owned();
    for viewing in [
        Viewing::Title {
            member: Whom::Defaults,
            id: "one".to_owned(),
        },
        Viewing::PartWay {
            member: Whom::Defaults,
            most: 1,
        },
        Viewing::Channels { member: member() },
        Viewing::Guide { member: member() },
    ] {
        assert!(reads(&Command::Viewing(viewing.clone())), "{viewing:?}");
    }
    assert!(!reads(&Command::Viewing(Viewing::Grant {
        member: member(),
        device: "phone".to_owned(),
    })));
    assert!(reads(&Command::Glossary) && !reads(&Command::AtBoot));
}
