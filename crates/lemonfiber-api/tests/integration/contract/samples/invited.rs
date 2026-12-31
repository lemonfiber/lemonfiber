//! What an invitation hands out.

/// An invitation with every way in it carries.
pub(super) fn an_invitation() -> lemonfiber_core::model::Invitation {
    lemonfiber_core::model::Invitation {
        name: "ana".to_owned(),
        address: "http://a-machine.local:8096".to_owned(),
        join: Some(
            "lemonfiber://join?address=https%3A%2F%2Fa-machine.local%3A8443&fingerprint=\
                     3b7c0e1d9a4f2b6c8e5d1a7f3c9b2e4d6a8f0c1e3b5d7f9a2c4e6b8d0f1a3c5e&stack=\
                     000102030405060708090a0b0c0d0e0f&expires=1791417600&name=ana&claim=\
                     4c8e2a6f1b9d3e7a5c0f8b2d6e4a1c9f"
                .to_owned(),
        ),
        unjoinable: None,
        caution: None,
        hours: 48,
        withdrawn: Vec::new(),
        suspended: Vec::new(),
        rehearsed: false,
        offer: None,
        standing: lemonfiber_core::model::InvitationStanding::Made,
        linked: lemonfiber_core::model::Linked::Made,
        entry: lemonfiber_core::model::InvitationEntry {
            link: Some(
                "http://a-machine.local:5056/invitation/4c8e2a6f1b9d3e7a5c0f8b2d6e4a1c9f"
                    .to_owned(),
            ),
            link_until: Some(lemonfiber_core::ports::Instant::from_seconds(1_791_417_600)),
            with_code: true,
            code: Some("bcdfghjkmn".to_owned()),
            encrypted: Some(false),
            reach_unknown: false,
            signed_out: vec![lemonfiber_core::model::ResetSignedOut {
                place: lemonfiber_core::model::SignedOutOf::RequestService,
                how: lemonfiber_core::model::SignedOutHow::StillSignedIn,
                said: "A device that was signed in at the request service stays signed in there"
                    .to_owned(),
            }],
            own_account: None,
            shared_before: false,
        },
        applied: Some(lemonfiber_core::model::Applied {
            limit: Some("nothing above about 12".to_owned()),
            libraries: vec!["Films".to_owned()],
            unrated: lemonfiber_core::ports::service::Unrated::HeldBack,
            requesting: lemonfiber_core::model::Linked::Made,
            asking: Some(lemonfiber_core::asking::Policy::EverythingWaits),
            filtering: "These limits are a content filter, not a lock".to_owned(),
        }),
    }
}

/// A password as long as one lemonfiber draws, the same one each time.
fn drawn() -> String {
    let digits: Vec<char> = ('0'..='9').chain('a'..='f').collect();
    let half: String = digits
        .iter()
        .zip(digits.iter().rev())
        .flat_map(|(one, other)| [*one, *other])
        .collect();
    half.repeat(2)
}

/// Another administrator given a new password, shown this once.
pub(super) fn an_administrator_reset() -> lemonfiber_core::model::AdministratorReset {
    lemonfiber_core::model::AdministratorReset {
        name: "sam".to_owned(),
        password: Some(lemonfiber_core::model::OncePassword::shown(&drawn())),
        restored: false,
        signed_out: an_invitation().entry.signed_out,
        rehearsed: false,
    }
}

/// A lost device that could be kept out, nothing done about it yet.
pub(super) fn a_device_shut_out() -> lemonfiber_core::model::DeviceShutOut {
    lemonfiber_core::model::DeviceShutOut {
        name: "ana".to_owned(),
        why: "the page an invitation is answered on is not served".to_owned(),
        does: lemonfiber_core::model::ShutOutBy::SwitchOff,
        said: "ana's account is switched off, so nobody gets in with it.".to_owned(),
        rehearsed: true,
        offer: Some("1a2b3c4d-5e6f7a8b".to_owned()),
    }
}
