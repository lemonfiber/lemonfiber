use lemonfiber_core::app::Outcome;
use lemonfiber_core::instant::Instant;
use lemonfiber_core::keys::{Claimed, Listed, Listing, Minted, Purpose, Secret, State};
use lemonfiber_fixtures::ports::Chance;

use super::{claimed, devices, imported, listing, minted, registered};
use crate::render::fixtures::drawn_under;

/// A secret minted from a source a test chose.
fn a_secret() -> Secret {
    let Some(secret) = Secret::mint(&Chance::exactly(Some(vec![7; 32]))) else {
        unreachable!("thirty-two bytes mint a secret")
    };
    secret
}

/// A key just minted, with an address and a pin where `served`.
fn just_minted(served: bool) -> Minted {
    Minted {
        name: "home-assistant".to_owned(),
        scope: "read".to_owned(),
        logs: Some("It reads the logs.".to_owned()),
        purpose: Purpose::HomeAssistant,
        secret: a_secret(),
        address: served.then(|| "https://192.168.1.9:8443".to_owned()),
        pin: Some("ab".repeat(32)),
        caution: (!served).then(|| "Nothing has served this stack yet.".to_owned()),
    }
}

/// One key in a listing.
fn a_key(name: &str, state: State, member_minted: bool) -> Listed {
    Listed {
        name: name.to_owned(),
        scope: "act".to_owned(),
        purpose: Purpose::Other,
        state,
        minted: Instant::from_seconds(1_791_180_000),
        used: None,
        revoked: (state == State::Revoked).then_some(Instant::from_seconds(1_791_183_600)),
        member_minted,
        proved_by: None,
    }
}

#[test]
fn a_minted_key_is_shown_once_with_what_a_client_elsewhere_needs() {
    let report = just_minted(true);
    let said = minted(&report).text();
    assert!(
        said.contains("Minted the key home-assistant, with the scope read"),
        "{said}"
    );
    assert!(said.contains(report.secret.as_str()), "{said}");
    assert!(said.contains("It reads the logs."), "{said}");
    assert!(said.contains("not shown again"), "{said}");
    assert!(
        drawn_under(
            &said,
            "The same secret, for a camera:",
            report.secret.as_str()
        ),
        "{said}"
    );
    assert!(said.contains("address  https://192.168.1.9:8443"), "{said}");
    assert!(
        said.contains(&format!("pin      {}", "ab".repeat(32))),
        "{said}"
    );
}

#[test]
fn a_key_minted_before_anything_served_the_stack_says_how_to_serve_it() {
    let said = minted(&just_minted(false)).text();
    assert!(!said.contains("address"), "{said}");
    assert!(
        said.contains("Nothing has served this stack yet."),
        "{said}"
    );
}

#[test]
fn the_listing_names_each_key_and_where_it_stands() {
    let said = listing(&Listing {
        keys: vec![
            a_key("ha", State::Active, false),
            a_key("old", State::Revoked, false),
            a_key("anas", State::Orphaned, true),
            a_key("bens", State::Unconfirmed, true),
            a_key("camera", State::Waiting, false),
        ],
        revoked: None,
        purposes: "What a purpose is worth.".to_owned(),
        rehearsed: false,
    })
    .text();
    assert!(said.contains("  ha  act  other  active"), "{said}");
    assert!(said.contains("never used"), "{said}");
    assert!(said.contains("revoked 2026-10-05T07:00:00"), "{said}");
    assert!(said.contains("orphaned"), "{said}");
    assert!(said.contains("minted by the member"), "{said}");
    assert!(said.contains("could not be asked"), "{said}");
    assert!(
        said.contains("  camera  act  other  waiting to be collected"),
        "{said}"
    );
    assert!(said.contains("What a purpose is worth."), "{said}");
}

#[test]
fn a_revoke_says_what_it_did_or_would_do() {
    let report = |rehearsed: bool| Listing {
        keys: vec![a_key("ha", State::Revoked, false)],
        revoked: Some("ha".to_owned()),
        purposes: String::new(),
        rehearsed,
    };
    assert!(
        listing(&report(false))
            .text()
            .contains("Revoked the key ha.")
    );
    assert!(
        listing(&report(true))
            .text()
            .contains("Revoking would refuse the key ha")
    );
}

#[test]
fn a_machine_with_no_keys_says_so() {
    let said = listing(&Listing {
        keys: Vec::new(),
        revoked: None,
        purposes: String::new(),
        rehearsed: false,
    })
    .text();
    assert!(said.contains("No key has been minted"), "{said}");
}

#[test]
fn a_key_in_use_says_when_it_was_last_used() {
    let mut key = a_key("ha", State::Active, false);
    key.used = Some(Instant::from_seconds(1_791_187_200));
    let said = listing(&Listing {
        keys: vec![key],
        revoked: None,
        purposes: "A purpose is what the minter said.".to_owned(),
        rehearsed: false,
    })
    .text();
    assert!(said.contains("last used 2026-10-05T08:00:00"), "{said}");
}

#[test]
fn a_claim_is_shown_once_as_a_link_and_a_code_with_when_it_lapses() {
    let link = format!("lemonfiber://key?claim=lfc_{}", "7".repeat(64));
    let said = claimed(&Claimed {
        name: "camera".to_owned(),
        scope: "read".to_owned(),
        logs: Some("It reads the logs.".to_owned()),
        purpose: Purpose::Other,
        link: link.clone(),
        lapses: Instant::from_seconds(1_791_180_600),
    })
    .text();
    assert!(
        said.contains("Minted the key camera as a claim, with the scope read, for other."),
        "{said}"
    );
    assert!(said.contains("It reads the logs."), "{said}");
    assert!(said.contains(&format!("  {link}")), "{said}");
    assert!(
        drawn_under(&said, "The same link, for a camera:", &link),
        "{said}"
    );
    assert!(said.contains("until 2026-10-05T06:10:00"), "{said}");
}

#[test]
fn a_key_a_device_key_proved_names_it() {
    let mut key = a_key("ha", State::Active, false);
    key.proved_by = Some("pixel".to_owned());
    let said = listing(&Listing {
        keys: vec![key],
        revoked: None,
        purposes: String::new(),
        rehearsed: false,
    })
    .text();
    assert!(said.contains("proved by the device key pixel"), "{said}");
}

/// One device key as a listing shows it, revoked where `revoked`.
fn a_device(revoked: bool) -> lemonfiber_core::device_keys::Listed {
    lemonfiber_core::device_keys::Listed {
        name: "pixel".to_owned(),
        fingerprint: "ab".repeat(32),
        backing: lemonfiber_core::device_keys::Backing::Strongbox,
        app: "ios:ABCDE12345.app.lemon".to_owned(),
        registered: Instant::from_seconds(1_791_849_600),
        used: (!revoked).then_some(Instant::from_seconds(1_791_853_200)),
        revoked: revoked.then_some(Instant::from_seconds(1_791_856_800)),
        credential: None,
    }
}

#[test]
fn a_device_key_registered_names_its_backing_app_and_fingerprint() {
    let said = registered(&lemonfiber_core::device_keys::Registered {
        name: "pixel".to_owned(),
        fingerprint: "ab".repeat(32),
        backing: lemonfiber_core::device_keys::Backing::Tee,
        app: "ios:ABCDE12345.app.lemon".to_owned(),
        registered: Instant::from_seconds(1_791_849_600),
    })
    .text();
    assert!(
        said.contains("Registered the device key pixel, held in tee"),
        "{said}"
    );
    assert!(said.contains(&"ab".repeat(32)), "{said}");
}

#[test]
fn the_device_keys_are_listed_with_where_each_stands_and_what_a_revoke_did() {
    let listed = |revoked: Option<&str>, rehearsed: bool| {
        devices(&lemonfiber_core::device_keys::Listing {
            keys: vec![a_device(false), a_device(true)],
            revoked: revoked.map(str::to_owned),
            rehearsed,
            metadata: Some(lemonfiber_core::device_keys::Held {
                serial: 92,
                next_update: Instant::from_seconds(1_794_009_600),
                imported: Instant::from_seconds(1_791_849_600),
            }),
        })
        .text()
    };
    let said = listed(None, false);
    assert!(said.contains("last used 2026-10-13T01:00:00 UTC"), "{said}");
    assert!(said.contains("never used"), "{said}");
    assert!(said.contains("revoked 2026-10-13T02:00:00 UTC"), "{said}");
    assert!(said.contains("active"), "{said}");
    assert!(
        said.contains("Authenticator metadata 92 imported 2026-10-13T00:00:00 UTC"),
        "{said}"
    );
    assert!(listed(Some("pixel"), false).contains("Revoked the device key pixel."));
    assert!(listed(Some("pixel"), true).contains("Revoking would refuse the device key pixel"));
    let none = devices(&lemonfiber_core::device_keys::Listing {
        keys: Vec::new(),
        revoked: None,
        rehearsed: false,
        metadata: None,
    })
    .text();
    assert!(none.contains("No device key has been registered"), "{none}");
    assert!(!none.contains("Authenticator metadata"), "{none}");
}

#[test]
fn only_a_device_key_outcome_is_shaped_as_one() {
    let other = lemonfiber_core::app::Outcome::Keys(Listing {
        keys: Vec::new(),
        revoked: None,
        purposes: String::new(),
        rehearsed: false,
    });
    assert!(super::device_keyed(&other).text().is_empty());
}

#[test]
fn metadata_imported_says_what_it_revoked_or_would_revoke() {
    let report = |revoked: Vec<String>, rehearsed: bool| {
        imported(&lemonfiber_core::device_keys::Imported {
            serial: 92,
            next_update: Instant::from_seconds(1_794_009_600),
            imported: Instant::from_seconds(1_791_849_600),
            revoked,
            rehearsed,
        })
        .text()
    };
    let quiet = report(Vec::new(), false);
    assert!(
        quiet.contains("Imported authenticator metadata 92."),
        "{quiet}"
    );
    assert!(!quiet.contains("compromised"), "{quiet}");
    let revoked = report(vec!["yubikey".to_owned()], false);
    assert!(
        revoked.contains("made yubikey, so they were revoked"),
        "{revoked}"
    );
    let rehearsed = report(vec!["yubikey".to_owned()], true);
    assert!(
        rehearsed.contains("Importing would keep authenticator metadata 92"),
        "{rehearsed}"
    );
    assert!(
        rehearsed.contains("which importing would revoke"),
        "{rehearsed}"
    );
}

/// One push endpoint, as a listing shows it.
fn a_push_endpoint() -> lemonfiber_core::push::Listed {
    lemonfiber_core::push::Listed {
        name: "pixel".to_owned(),
        host: "push.example".to_owned(),
        fingerprint: "f7a263f8786e9f95".to_owned(),
        registered: Instant::from_seconds(1_794_009_600),
    }
}

#[test]
fn a_push_endpoint_registered_says_it_is_woken_or_would_be() {
    let mut report = lemonfiber_core::push::Registered {
        name: "pixel".to_owned(),
        host: "push.example".to_owned(),
        fingerprint: "f7a263f8786e9f95".to_owned(),
        registered: Instant::from_seconds(1_794_009_600),
        note: None,
        rehearsed: false,
    };
    let said = super::pushed(&report).text();
    assert!(
        said.contains("Registered the push endpoint pixel"),
        "{said}"
    );
    report.rehearsed = true;
    report.note = Some("It leaves the self-hosted posture.".to_owned());
    let said = super::pushed(&report).text();
    assert!(said.contains("Registering would"), "{said}");
    assert!(
        said.contains("It leaves the self-hosted posture."),
        "{said}"
    );
}

#[test]
fn the_key_a_browser_subscribes_with_and_what_a_wake_said_are_printed() {
    let key = Outcome::PushKey(lemonfiber_core::push::PushKey {
        public_key: "BEl62iUY".to_owned(),
    });
    let wake = Outcome::Wake(lemonfiber_core::push::Wake {
        id: "w1".to_owned(),
        title: "lemonfiber".to_owned(),
        says: "Sonarr stopped answering".to_owned(),
        sent: Instant::from_seconds(1_794_009_600),
    });

    assert!(super::waking(&key).text().contains("BEl62iUY"));
    assert!(
        super::waking(&wake)
            .text()
            .contains("lemonfiber: Sonarr stopped answering")
    );
    let registered = Outcome::PushEndpoint(lemonfiber_core::push::Registered {
        name: "pixel".to_owned(),
        host: "push.example".to_owned(),
        fingerprint: "f7a263f8786e9f95".to_owned(),
        registered: Instant::from_seconds(1_794_009_600),
        note: None,
        rehearsed: false,
    });
    assert!(super::waking(&registered).text().is_empty());
}

#[test]
fn the_push_endpoints_are_listed_and_a_removal_is_said() {
    let mut report = lemonfiber_core::push::Listing {
        endpoints: Vec::new(),
        removed: None,
        rehearsed: false,
    };
    let said = super::pushes(&report).text();
    assert!(
        said.contains("No push endpoint has been registered"),
        "{said}"
    );

    report.endpoints.push(a_push_endpoint());
    let said = super::pushes(&report).text();
    assert!(
        said.contains("pixel  push.example (f7a263f8786e9f95)"),
        "{said}"
    );
    assert!(!said.contains("https://"), "{said}");

    report.removed = Some("tablet".to_owned());
    let said = super::pushes(&report).text();
    assert!(said.contains("Removed the push endpoint tablet"), "{said}");

    report.rehearsed = true;
    let said = super::pushes(&report).text();
    assert!(
        said.contains("Removing would stop waking the push endpoint tablet"),
        "{said}"
    );
}

#[test]
fn what_made_no_key_shows_nothing() {
    let other = Outcome::Password(lemonfiber_core::app::password::PasswordReport {
        device_keys_revoked: false,
    });
    assert_eq!(super::made(&other).text(), "");
}
