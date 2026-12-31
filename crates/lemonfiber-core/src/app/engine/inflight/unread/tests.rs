use super::{Because, Unread};
use crate::dashboard::Protocol;
use crate::ports::service::Failure;

/// A torrent client running as `service` that did not say, `because`.
fn one(service: &str, because: Because) -> Unread {
    Unread {
        service: service.to_owned(),
        protocol: Protocol::Torrent,
        because,
    }
}

/// Clients of one reason are said together, and each reason in its own words.
#[test]
fn each_client_is_said_with_why_it_did_not_say() {
    let silent = [one("a", Because::Silent), one("b", Because::Silent)];
    let mixed = [
        one("c", Because::Unasked),
        one("b", Because::Refused),
        one("a", Because::Silent),
    ];

    assert_eq!(Unread::said(&[]), None);
    assert_eq!(
        Unread::said(&silent).as_deref(),
        Some("a, b did not answer, so it cannot be told whether anything is downloading there.")
    );
    assert_eq!(
        Unread::why(&mixed).as_deref(),
        Some(
            "a did not answer; b answered without saying what it is downloading; c could not \
             be asked"
        )
    );
}

/// Only a client nothing came back from did not answer: one that refused did.
#[test]
fn a_client_that_refused_is_not_one_that_did_not_answer() {
    let service = String::new;
    for (failure, because) in [
        (Failure::Unavailable { service: service() }, Because::Silent),
        (
            Failure::Unauthorised { service: service() },
            Because::Refused,
        ),
        (Failure::Remembered { service: service() }, Because::Refused),
        (
            Failure::Refused {
                service: service(),
                detail: service(),
            },
            Because::Refused,
        ),
        (
            Failure::Unsupported {
                service: service(),
                detail: service(),
                behind: None,
            },
            Because::Refused,
        ),
        (
            Failure::Disallowed {
                service: service(),
                detail: service(),
            },
            Because::Refused,
        ),
    ] {
        assert_eq!(Because::of(&failure), because, "{failure:?}");
    }
}
