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
