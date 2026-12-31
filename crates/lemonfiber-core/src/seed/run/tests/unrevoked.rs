//! A new key nobody is to hold, taken back, and one the media server does not revoke said to
//! open it still.

use lemonfiber_fixtures::keying::Keys;

use super::super::minted::{retired, revoking, unhanded};
use super::*;

#[tokio::test]
async fn a_key_taken_back_leaves_why_and_one_that_is_not_says_it_opens_the_media_server() {
    let why = State::Skipped {
        reason: "no route".to_owned(),
    };
    let revoking = Keys::answering(&[]);
    assert_eq!(unhanded(revoking.as_ref(), "fresh", why.clone()).await, why);
    assert_eq!(revoking.calls(), ["revoke fresh"]);

    let left = unhanded(Keys::keeping().as_ref(), "fresh", why).await;
    assert!(
        matches!(&left, State::Failed { detail }
            if detail.contains("could not be revoked again")
                && detail.contains("opens the media server until lemonfiber seed")
                && !detail.contains("fresh")),
        "{left:?}"
    );
}

/// One key the media server does not revoke keeps none after it from being asked, and what is
/// left open is said, whether the server refused or did not answer.
#[tokio::test]
async fn every_key_to_take_away_is_asked_and_those_left_open_are_counted() {
    let keys = ["one".to_owned(), "two".to_owned()];
    let open = Keys::keeping();
    let ctx = a_context().build();
    let Some(server) = served(&[media_server_svc()]) else {
        unreachable!("the media server is one keys are made at");
    };

    let states = [
        revoking(open.as_ref(), &keys).await,
        retired(&ctx, open.as_ref(), (&server, "app"), "The key", &keys)
            .await
            .map_or(State::Wired, |one| one.state),
    ];

    assert_eq!(
        open.calls(),
        ["revoke one", "revoke two", "revoke one", "revoke two"]
    );
    for state in states {
        assert!(
            matches!(&state, State::Failed { detail }
                if detail.contains("2 of the 2")
                    && detail.contains("opens the media server still")
                    && detail.contains("lemonfiber seed")),
            "{state:?}"
        );
    }
    assert_eq!(
        revoking(Keys::answering(&[]).as_ref(), &keys).await,
        State::Wired
    );
}
