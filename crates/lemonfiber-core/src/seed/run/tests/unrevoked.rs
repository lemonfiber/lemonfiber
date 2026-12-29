//! A new key nobody is to hold, taken back, and one the media server does not revoke said to
//! open it still.

use lemonfiber_fixtures::keying::Keys;

use super::super::minted::unhanded;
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
                && detail.contains("opens the media server until `lemonfiber seed`")
                && !detail.contains("fresh")),
        "{left:?}"
    );
}
