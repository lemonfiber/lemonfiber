use super::{held, taken, Read, UNRECORDED};
use crate::app::plugins::MoveOffered;

/// An install that answered with nothing to record took no move, and says so.
#[test]
fn an_install_answering_with_nothing_to_record_took_no_move() {
    assert_eq!(held(None), Err(UNRECORDED.to_owned()));
}

/// A move whose install lists an approval that was not given is not taken, and stays on
/// offer naming the approval, before its install is asked anything.
#[tokio::test]
async fn a_move_whose_approval_was_not_given_is_left_on_offer_naming_it() {
    let ctx = crate::test_support::a_context().build();
    let read = [Read {
        offered: MoveOffered {
            plugin: "jellyfin".to_owned(),
            service: "jellyfin".to_owned(),
            configured_by: None,
            taking: Vec::new(),
            approvals: vec!["render@jellyfin".to_owned()],
        },
        agreement: Ok("its-install".to_owned()),
        taking: Vec::new(),
        approvals: vec!["render@jellyfin".to_owned()],
    }];

    let moved = taken(&ctx, &read, &[]).await;

    let [one] = moved.as_slice() else {
        unreachable!("one move was offered, so one is said: {moved:?}")
    };
    assert!(!one.taken);
    assert!(
        one.why
            .as_deref()
            .is_some_and(|why| why.contains("render@jellyfin")),
        "{one:?}"
    );
}
