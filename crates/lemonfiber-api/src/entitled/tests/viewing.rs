use lemonfiber_core::app::{Command, Live, PlayFrom, Shown, Viewing};
use lemonfiber_core::keys::Scope;
use lemonfiber_core::ports::service::HowFar;

use super::super::{may, Door, Permitted};
use super::{key, member, named, ASKING, SOMEBODY_ELSE};

/// Every one of a member's viewing requests, naming `whose`.
fn every(whose: &str) -> Vec<Command> {
    let member = || whose.to_owned();
    let title = || "f1".to_owned();
    let mut asked = vec![
        Viewing::Title {
            member: named(whose),
            id: title(),
        },
        Viewing::PartWay {
            member: named(whose),
            most: 3,
        },
        Viewing::Grant {
            member: member(),
            device: "a-phone".to_owned(),
        },
        Viewing::Watched {
            member: member(),
            id: title(),
            how_far: HowFar {
                position: 60,
                ended: false,
            },
        },
        Viewing::Channels { member: member() },
        Viewing::Guide { member: member() },
        Viewing::FlagSubtitle {
            member: member(),
            id: title(),
            language: "nl".to_owned(),
        },
        Viewing::ApproveDevice {
            member: member(),
            code: Shown("482913".to_owned()),
        },
        Viewing::Spoke { member: member() },
    ];
    let lives = [
        Live::Open("one".to_owned()),
        Live::OpenInBrowser {
            channel: "one".to_owned(),
            device: "a-browser".to_owned(),
        },
        Live::Renew("stream".to_owned()),
        Live::Stop("stream".to_owned()),
    ];
    asked.extend(lives.map(|live| Viewing::Tune {
        member: member(),
        live,
    }));
    let sources = [
        PlayFrom::Device("a-browser".to_owned()),
        PlayFrom::Pass("a-pass".to_owned()),
    ];
    asked.extend(sources.map(|from| Viewing::Play {
        member: member(),
        id: title(),
        from,
    }));
    asked.into_iter().map(Command::Viewing).collect()
}

/// Whatever a request names, the account acted on is the one the session was opened for,
/// at either door.
#[test]
fn every_viewing_request_acts_on_the_account_signed_in_whoever_it_names() {
    for door in [Door::Reading, Door::Acting] {
        for whose in [SOMEBODY_ELSE, ""] {
            for (asked, theirs) in every(whose).into_iter().zip(every(ASKING)) {
                assert_eq!(
                    may(&member(), door, asked.clone()),
                    Permitted::This(theirs),
                    "{asked:?}"
                );
            }
        }
    }
}

/// A key scoped to a member acts on that member's account alone, and lets no device in.
#[test]
fn a_member_keys_viewing_request_acts_on_that_member_whoever_it_names() {
    let theirs = key(Scope::Member {
        id: ASKING.to_owned(),
        name: "ana".to_owned(),
    });
    for (asked, own) in every(SOMEBODY_ELSE).into_iter().zip(every(ASKING)) {
        let lets_in = matches!(asked, Command::Viewing(Viewing::ApproveDevice { .. }));
        let wanted = if lets_in {
            Permitted::Nothing
        } else {
            Permitted::This(own)
        };
        assert_eq!(
            may(&theirs, Door::Acting, asked.clone()),
            wanted,
            "{asked:?}"
        );
    }
}
