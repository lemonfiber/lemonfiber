use std::sync::Arc;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_fixtures::http::{Answer, Fake};

use super::taken_off;
use crate::ports::service::{Access, Locks, Member};
use crate::seed::State;
use crate::test_support::media;

/// lemonfiber's own account, locked as `locks` says.
fn own(locks: Option<Locks>) -> Member {
    Member {
        id: "1".to_owned(),
        name: crate::config::MEDIA_SERVER_ADMIN_USER.to_owned(),
        access: Access {
            administrator: true,
            ..Access::default()
        },
        locks,
        ..Member::default()
    }
}

/// Somebody else who administers the server and is locked after five.
fn another() -> Member {
    Member {
        id: "2".to_owned(),
        name: "ana".to_owned(),
        ..own(Some(Locks::After { wrong: 5 }))
    }
}

/// What the seed says where the server shows `shown`, each time it is asked, and answers `taking`
/// to having the limit taken off; with the accounts it was asked to take it off.
async fn seeded(
    shown: &[Member],
    taking: Answer,
    rehearsing: bool,
) -> (Option<State>, Vec<String>) {
    let shown = shown
        .iter()
        .map(|own| media::answered(&[another(), own.clone()]))
        .collect();
    let http = Fake::by_path_in_turn(vec![
        (media::identity("household"), shown),
        (media::identity("never_lock"), vec![taking]),
    ]);
    let adapter = media::MOVED.contracted(Arc::clone(&http) as Arc<_>);
    let client = source::Adapter(adapter.declaring(&["identity.source@1.5".to_owned()]));

    let state = taken_off("Jellyfin", &client, rehearsing).await;

    (state, media::asked_about(&http.requests(), "never_lock"))
}

const LIMITED: Option<Locks> = Some(Locks::After { wrong: 5 });

/// The limit comes off lemonfiber's own account alone, and that it did is read back.
#[tokio::test]
async fn the_limit_is_taken_off_our_own_account_and_no_other() {
    let shown = [own(LIMITED), own(Some(Locks::Never))];

    let (state, asked) = seeded(&shown, media::taken(), false).await;

    assert_eq!(state, Some(State::Wired));
    assert_eq!(asked, ["1"]);
}

/// Nothing is said or written where there is no limit to take off, a server that locks by a rule
/// of its own among those, and where the account does not administer the server.
#[tokio::test]
async fn an_account_without_a_limit_is_left_alone() {
    let mut member = own(LIMITED);
    member.access.administrator = false;
    for left in [
        own(Some(Locks::Never)),
        own(Some(Locks::OwnRule)),
        own(None),
        member,
    ] {
        let (state, asked) = seeded(&[left], media::taken(), false).await;

        assert_eq!(state, None);
        assert!(asked.is_empty());
    }
}

/// A limit that stays, since the plugin cannot take it off or the account could not be read, is
/// never passed over in silence: that would read as there being none.
#[tokio::test]
async fn a_limit_that_could_not_be_taken_off_is_said() {
    let unsupported = media::refused(lemonfiber_contract::wire::Kind::Unsupported);
    let (cannot, _) = seeded(&[own(LIMITED)], unsupported, false).await;
    assert!(
        matches!(
            &cannot,
            Some(State::Unmatched { reason })
                if reason.contains("still lock") && !reason.contains("lemonfiber update")
        ),
        "a newer plugin does not help where the server cannot do it: {cannot:?}"
    );

    let http = Fake::by_path_in_turn(vec![(
        media::identity("household"),
        vec![media::refusing()],
    )]);
    let adapter = media::MOVED.contracted(http as Arc<_>);
    let client = source::Adapter(adapter.declaring(&["identity.source@1.5".to_owned()]));
    let unread = taken_off("Jellyfin", &client, false).await;
    assert!(matches!(unread, Some(State::Failed { .. })), "{unread:?}");
}

/// A rehearsal says what it would do and does not do it.
#[tokio::test]
async fn a_rehearsal_takes_no_limit_off() {
    let (state, asked) = seeded(&[own(LIMITED)], media::taken(), true).await;

    assert!(matches!(
        state,
        Some(State::WouldWire { yours: Some(yours), .. }) if yours.contains('5')
    ));
    assert!(asked.is_empty());
}

/// An account the lock switched off before stays off, and a limit that stayed is no success.
#[tokio::test]
async fn what_is_still_wrong_afterwards_is_said() {
    let mut off = own(Some(Locks::Never));
    off.access.disabled = true;
    for (after, words) in [
        (vec![off], "still switched off"),
        (vec![own(LIMITED)], "still locks"),
    ] {
        let shown = [vec![own(LIMITED)], after].concat();

        let (state, _) = seeded(&shown, media::taken(), false).await;

        assert!(
            matches!(&state, Some(State::Failed { detail }) if detail.contains(words)),
            "{state:?}"
        );
    }
    let (state, _) = seeded(&[own(LIMITED)], media::refusing(), false).await;
    assert!(matches!(state, Some(State::Failed { .. })), "{state:?}");
}
