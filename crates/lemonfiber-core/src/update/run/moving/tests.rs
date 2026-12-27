use super::{held, taken, updates, Read, UNRECORDED};
use crate::app::plugins::MoveOffered;

/// An install that answered with nothing to record took no move, and says so.
#[tokio::test]
async fn an_install_answering_with_nothing_to_record_took_no_move() {
    let nothing = crate::app::plugins::plugins(
        &crate::test_support::a_context().build(),
        &crate::app::plugins::Asked::Recorded,
    )
    .await;

    assert_eq!(
        nothing.map(|installs| held(&installs)).ok(),
        Some(Err(UNRECORDED.to_owned()))
    );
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
            from: None,
            shipped_in: None,
            withdrawn: None,
            changes: Vec::new(),
            taking: Vec::new(),
            approvals: vec!["render@jellyfin".to_owned()],
        },
        agreement: Ok("its-install".to_owned()),
        taking: Vec::new(),
        approvals: vec!["render@jellyfin".to_owned()],
        standing: Vec::new(),
        changes: Vec::new(),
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

/// A plugin whose service has been through a later version than the one it would be updated
/// to is not updated, says why, and is nothing a backup is made for.
#[tokio::test]
async fn an_update_to_an_earlier_version_than_a_service_has_been_through_is_not_taken() {
    let ctx = crate::test_support::a_context().build();
    let reading = |to: &str| Read {
        offered: MoveOffered {
            plugin: "seerr".to_owned(),
            service: "seerr".to_owned(),
            configured_by: None,
            from: Some("0.21.0".to_owned()),
            shipped_in: None,
            withdrawn: None,
            changes: Vec::new(),
            taking: Vec::new(),
            approvals: Vec::new(),
        },
        agreement: Ok("its-update".to_owned()),
        taking: Vec::new(),
        approvals: Vec::new(),
        standing: Vec::new(),
        changes: crate::update::change("seerr", "3.4.0", to)
            .into_iter()
            .collect(),
    };

    let moved = taken(&ctx, &[reading("3.3.0")], &[]).await;

    let [one] = moved.as_slice() else {
        unreachable!("one update was offered, so one is said: {moved:?}")
    };
    assert!(!one.taken);
    assert_eq!(one.from.as_deref(), Some("0.21.0"));
    assert!(
        one.why
            .as_deref()
            .is_some_and(|why| why.starts_with("of seerr: ") && why.contains("3.4.0")),
        "{one:?}"
    );
    assert!(!updates(&[reading("3.3.0")], &[]));
    assert!(updates(&[reading("3.5.0")], &[]));
}
