use super::{InvitationEntry, ResetSignedOut, SignedOutHow, SignedOutOf};

#[test]
fn a_debug_print_of_what_an_invitation_hands_out_holds_no_link_and_no_code() {
    let entry = InvitationEntry {
        link: Some("http://a-machine.local:5056/invitation/the-secret".to_owned()),
        code: Some("bcdfghjkmn".to_owned()),
        with_code: true,
        encrypted: Some(false),
        signed_out: vec![ResetSignedOut {
            place: SignedOutOf::RequestService,
            how: SignedOutHow::StillSignedIn,
            said: "still signed in".to_owned(),
        }],
        ..InvitationEntry::default()
    };

    let printed = format!("{entry:?}");

    assert!(!printed.contains("the-secret") && !printed.contains("bcdfghjkmn"));
    assert!(printed.contains("with_code: true") && printed.contains("still signed in"));
}

/// The command for a lost device is named for the request service alone: to say what it comes to,
/// and once that was said, to go ahead.
#[test]
fn a_place_names_the_command_for_a_lost_device() {
    let at = |place, how| ResetSignedOut {
        place,
        how,
        said: String::new(),
    };
    for (place, how, rehearsed, command) in [
        (
            SignedOutOf::RequestService,
            SignedOutHow::StillSignedIn,
            false,
            Some("lemonfiber reissue ana --lost"),
        ),
        (
            SignedOutOf::RequestService,
            SignedOutHow::SignedOut,
            true,
            Some("lemonfiber reissue ana --lost --confirm"),
        ),
        (
            SignedOutOf::RequestService,
            SignedOutHow::SignedOut,
            false,
            None,
        ),
        (
            SignedOutOf::RequestService,
            SignedOutHow::NotKnown,
            true,
            Some("lemonfiber reissue ana --lost --confirm"),
        ),
        (
            SignedOutOf::RequestService,
            SignedOutHow::NotKnown,
            false,
            Some("lemonfiber reissue ana --lost"),
        ),
        (
            SignedOutOf::MediaServer,
            SignedOutHow::NotKnown,
            false,
            None,
        ),
    ] {
        let named = at(place, how).for_a_lost_device("ana", rehearsed);
        assert_eq!(named.as_deref(), command, "{place:?} {how:?}");
    }
}
