use rcgen::KeyPair;
use serde_json::json;

use super::{asserted, challenge, rose, Assertion, Unasserted};
use crate::device_keys::attestation::webauthn::Console;
use crate::device_keys::proof::Mint;
use crate::device_keys::testing::{pair, public, signed};
use crate::device_keys::{encoded, PublicKey};

const ISSUED: &str = "aXNzdWVkLWNoYWxsZW5nZQ";

const MINT: Mint<'static> = Mint {
    name: "home-assistant",
    scope: "read",
    purpose: "home-assistant",
    claim: false,
};

fn console() -> Console {
    Console {
        origin: "https://house.example:8443".to_owned(),
        host: "house.example".to_owned(),
    }
}

/// One assertion as a browser sends it, with each part a test can change.
struct Made {
    pair: KeyPair,
    kind: &'static str,
    challenge: Option<String>,
    origin: &'static str,
    framed: bool,
    host: &'static str,
    flags: u8,
    count: u32,
}

impl Made {
    fn new() -> Self {
        Self {
            pair: pair(),
            kind: "webauthn.get",
            challenge: None,
            origin: "https://house.example:8443",
            framed: false,
            host: "house.example",
            flags: 0x05,
            count: 8,
        }
    }

    fn key(&self) -> PublicKey {
        public(&self.pair)
    }

    fn assertion(&self) -> Assertion {
        let data = [
            ring::digest::digest(&ring::digest::SHA256, self.host.as_bytes())
                .as_ref()
                .to_vec(),
            vec![self.flags],
            self.count.to_be_bytes().to_vec(),
        ]
        .concat();
        let client = json!({
            "type": self.kind,
            "challenge": self.challenge.clone().or_else(|| challenge(&MINT, ISSUED)),
            "origin": self.origin,
            "crossOrigin": self.framed,
        })
        .to_string();
        let message = [
            data.as_slice(),
            ring::digest::digest(&ring::digest::SHA256, client.as_bytes()).as_ref(),
        ]
        .concat();
        Assertion {
            authenticator_data: encoded(&data),
            client_data: encoded(client.as_bytes()),
            signature: encoded(&signed(&self.pair, &message)),
        }
    }

    fn checked(&self) -> Result<u32, Unasserted> {
        asserted(&self.assertion(), &MINT, ISSUED, &console(), &self.key())
    }
}

#[test]
fn the_challenge_is_the_digest_of_what_a_phone_signs_and_no_line_end_makes_one() {
    let text = MINT.signed(ISSUED);
    let digest = ring::digest::digest(&ring::digest::SHA256, text.as_bytes());
    assert_eq!(challenge(&MINT, ISSUED), Some(encoded(digest.as_ref())));
    let split = Mint {
        name: "two\nlines",
        ..MINT
    };
    assert_eq!(challenge(&split, ISSUED), None);
    assert_eq!(challenge(&MINT, "a\nb"), None);
}

#[test]
fn an_assertion_over_the_mint_at_the_console_proves_it_and_gives_its_count() {
    assert_eq!(Made::new().checked(), Ok(8));
    let uncounting = Made {
        count: 0,
        ..Made::new()
    };
    assert_eq!(uncounting.checked(), Ok(0));
}

#[test]
fn a_count_rises_past_the_one_kept_or_both_are_zero() {
    assert!(rose(7, 8));
    assert!(rose(0, 8));
    assert!(rose(0, 0));
    assert!(!rose(8, 8));
    assert!(!rose(9, 8));
    assert!(!rose(3, 0));
}

#[test]
fn an_assertion_made_elsewhere_is_not_the_consoles() {
    for made in [
        Made {
            origin: "https://elsewhere.example",
            ..Made::new()
        },
        Made {
            host: "elsewhere.example",
            ..Made::new()
        },
        Made {
            framed: true,
            ..Made::new()
        },
    ] {
        assert_eq!(made.checked(), Err(Unasserted::NotTheConsole));
    }
}

#[test]
fn the_flags_refuse_an_absent_or_unverified_user() {
    let absent = Made {
        flags: 0x04,
        ..Made::new()
    };
    assert_eq!(absent.checked(), Err(Unasserted::Wrong));
    let unverified = Made {
        flags: 0x01,
        ..Made::new()
    };
    assert_eq!(unverified.checked(), Err(Unasserted::UserNotVerified));
}

#[test]
fn another_kind_another_challenge_another_key_or_anything_unreadable_is_wrong() {
    let made = Made::new();
    for other in [
        Made {
            kind: "webauthn.create",
            ..Made::new()
        },
        Made {
            challenge: Some(ISSUED.to_owned()),
            ..Made::new()
        },
    ] {
        assert_eq!(other.checked(), Err(Unasserted::Wrong));
    }
    let another_key = public(&pair());
    let wrong_key = asserted(&made.assertion(), &MINT, ISSUED, &console(), &another_key);
    assert_eq!(wrong_key, Err(Unasserted::Wrong));
    let split = Mint {
        purpose: "a\nb",
        ..MINT
    };
    let split = asserted(&made.assertion(), &split, ISSUED, &console(), &made.key());
    assert_eq!(split, Err(Unasserted::Wrong));
    let assertion = made.assertion();
    let short = Assertion {
        authenticator_data: encoded(&[0; 33]),
        ..assertion.clone()
    };
    let hash = ring::digest::digest(&ring::digest::SHA256, b"house.example");
    let uncounted = Assertion {
        authenticator_data: encoded(&[hash.as_ref(), &[0x05, 0, 0]].concat()),
        ..assertion.clone()
    };
    for broken in [
        uncounted,
        Assertion {
            authenticator_data: "!".to_owned(),
            ..assertion.clone()
        },
        Assertion {
            client_data: "!".to_owned(),
            ..assertion.clone()
        },
        Assertion {
            signature: "!".to_owned(),
            ..assertion.clone()
        },
        Assertion {
            client_data: encoded(b"not json"),
            ..assertion.clone()
        },
        Assertion {
            authenticator_data: encoded(hash.as_ref()),
            ..assertion.clone()
        },
    ] {
        let read = asserted(&broken, &MINT, ISSUED, &console(), &made.key());
        assert_eq!(read, Err(Unasserted::Wrong));
    }
    let read = asserted(&short, &MINT, ISSUED, &console(), &made.key());
    assert_eq!(read, Err(Unasserted::NotTheConsole));
    assert_eq!(format!("{assertion:?}"), "Assertion");
}
