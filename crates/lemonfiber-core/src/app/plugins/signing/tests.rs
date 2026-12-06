use crate::plugin::catalogue::Entry;
use crate::plugin::{Provenance, Signer, Vouch};

use super::super::fetching::{Fetched, Vouched};
use super::{named, unchecked, unsigned};

/// A P-256 public key's shape, as an entry carries it: the wrapper the curve fixes and a
/// point.
const PEM: &str = "-----BEGIN PUBLIC KEY-----\nMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEAQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyAhIiMkJSYnKCkqKywtLi8wMTIzNDU2Nzg5Ojs8PT4/QA==\n-----END PUBLIC KEY-----\n";

fn entry(keys: Vec<Signer>) -> Entry {
    Entry {
        id: "komga".to_owned(),
        origin: "https://example.org/plugin-komga".to_owned(),
        revision: "8fa05ba718f70624f2c122f8c0371d47e6c90d0e".to_owned(),
        keys,
        ..Entry::default()
    }
}

fn from<'a>(vouched: &'a Vouched<'a>) -> Fetched<'a> {
    Fetched {
        url: "https://example.org/plugin-komga",
        commit: "8fa05ba718f70624f2c122f8c0371d47e6c90d0e",
        vouched: Some(vouched),
    }
}

#[test]
fn a_plugin_the_catalogue_did_not_vouch_for_is_checked_against_no_key() {
    let named = named("komga", None);

    assert!(named.as_ref().is_ok_and(Vec::is_empty), "{named:?}");
}

#[test]
fn each_pem_key_the_entry_names_is_checked_and_an_identity_is_not_read_as_one() {
    let entry = entry(vec![
        Signer::Pem {
            pem: PEM.to_owned(),
        },
        Signer::Identity {
            issuer: "https://token.actions.githubusercontent.com".to_owned(),
            subject: "https://github.com/lemonfiber/plugin-komga/.github/workflows/release.yml@refs/tags/v1.0.0".to_owned(),
        },
    ]);
    let vouched = Vouched {
        entry: &entry,
        signed: "the lemonfiber-plugins catalogue key",
    };

    let named = named("komga", Some(&from(&vouched)));

    assert_eq!(
        named.map(|keys| keys.into_iter().map(|key| key.named).collect::<Vec<_>>()),
        Ok(vec!["komga's catalogue key 1".to_owned()])
    );
}

#[test]
fn a_key_named_that_is_not_one_lemonfiber_reads_refuses_the_install() {
    let entry = entry(vec![Signer::Pem {
        pem: "not a key".to_owned(),
    }]);
    let vouched = Vouched {
        entry: &entry,
        signed: "the lemonfiber-plugins catalogue key",
    };

    let named = named("komga", Some(&from(&vouched)));

    assert_eq!(
        named.err().map(|problem| problem.code),
        Some(crate::error::codes::plugin::NAMED_KEY_UNREADABLE)
    );
}

#[test]
fn a_signature_that_does_not_hold_is_refused_naming_the_service_the_image_and_why() {
    let refused = Vouch {
        service: "komga".to_owned(),
        image: "docker.io/gotson/komga".to_owned(),
        digest: "sha256:4f53".to_owned(),
        held: Provenance::Refused {
            why: "no key named made it".to_owned(),
        },
        built_on: None,
    };

    let problem = unsigned("komga", &refused);

    assert_eq!(problem.code, crate::error::codes::plugin::UNSIGNED_AS_NAMED);
    assert!(
        problem.summary.contains("komga service"),
        "{}",
        problem.summary
    );
    assert_eq!(
        problem.detail.as_deref(),
        Some("docker.io/gotson/komga@sha256:4f53: no key named made it")
    );
}

#[test]
fn a_refusal_beside_a_named_identity_establishes_nothing_rather_than_refusing() {
    let refused = Vouch {
        service: "komga".to_owned(),
        image: "docker.io/gotson/komga".to_owned(),
        digest: "sha256:4f53".to_owned(),
        held: Provenance::Refused {
            why: "no key named made it".to_owned(),
        },
        built_on: None,
    };

    let read = unchecked(refused);

    assert_eq!(read.held.as_str(), "unproven");
    assert!(read
        .held
        .why()
        .starts_with("no key named made it; a keyless identity"));
}
