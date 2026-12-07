use crate::plugin::catalogue::Entry;
use crate::plugin::{Provenance, Signer, Vouch};
use lemonfiber_fixtures::registered::Registered;

use super::super::fetching::{Fetched, Vouched};
use super::{checked, chosen, named, unsigned};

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

fn pem() -> Signer {
    Signer::Pem {
        pem: PEM.to_owned(),
    }
}

#[test]
fn a_plugin_from_a_source_the_operator_names_is_checked_against_the_keys_they_name() {
    let operator = [pem()];

    let (signers, whose) = chosen(None, &operator);
    let named = named("komga", signers, whose);

    assert_eq!(
        named.map(|(keys, _)| keys.into_iter().map(|key| key.named).collect::<Vec<_>>()),
        Ok(vec!["komga's named key 1".to_owned()])
    );
}

#[test]
fn a_plugin_from_a_source_the_operator_names_without_a_key_is_checked_against_none() {
    let (signers, _) = chosen(None, &[]);

    assert!(signers.is_empty());
}

#[test]
fn a_catalogue_plugin_is_checked_against_its_entry_and_never_the_operators_keys() {
    let entry = entry(Vec::new());
    let vouched = Vouched {
        entry: &entry,
        signed: "the lemonfiber-plugins catalogue key",
    };
    let operator = [pem()];

    let (signers, whose) = chosen(Some(&from(&vouched)), &operator);

    assert_eq!((signers.len(), whose), (0, "catalogue"));
}

#[test]
fn each_key_and_identity_the_entry_names_is_read_as_what_it_is() {
    let entry = entry(vec![
        pem(),
        Signer::Identity {
            issuer: "https://token.actions.githubusercontent.com".to_owned(),
            subject: "https://github.com/lemonfiber/plugin-komga/.github/workflows/release.yml@refs/tags/v1.0.0".to_owned(),
        },
    ]);
    let vouched = Vouched {
        entry: &entry,
        signed: "the lemonfiber-plugins catalogue key",
    };

    let fetched = from(&vouched);
    let (signers, whose) = chosen(Some(&fetched), &[]);
    let named = named("komga", signers, whose);

    assert_eq!(
        named.map(|(keys, identities)| {
            (
                keys.into_iter().map(|key| key.named).collect::<Vec<_>>(),
                identities
                    .into_iter()
                    .map(|identity| identity.named)
                    .collect::<Vec<_>>(),
            )
        }),
        Ok((
            vec!["komga's catalogue key 1".to_owned()],
            vec!["komga's catalogue key 2".to_owned()]
        ))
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

    let fetched = from(&vouched);
    let (signers, whose) = chosen(Some(&fetched), &[]);
    let named = named("komga", signers, whose);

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

/// A manifest pinning one image, in the shape a plugin's source takes.
fn manifest() -> Option<lemonfiber_plugin::Manifest> {
    lemonfiber_plugin::Manifest::from_toml(
        r#"
schema_version = 1

[plugin]
id          = "komga"
name        = "Komga"
version     = "1.2.0"
description = "Reads your comics on any browser"
without_it  = "Files on disk, no way to read them"
upstream    = "https://github.com/gotson/komga"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "komga"
name        = "Komga"
image       = "docker.io/gotson/komga"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.11.0"
criticality = "important"
"#,
    )
    .ok()
}

/// What checking that manifest came to, vouched for by an entry naming `keys`, against a
/// registry offering one signature no key holds and no attestation.
async fn checked_naming(
    name: &str,
    keys: Vec<Signer>,
) -> Option<Result<Vec<Vouch>, Box<crate::error::Problem>>> {
    let registry = Registered::bundling(
        Ok(vec![lemonfiber_ports::registry::Offered {
            payload: "not a signing document".to_owned(),
            signature: vec![1, 2, 3],
            certified: None,
        }]),
        Ok(Vec::new()),
    );
    checked_against(name, keys, registry).await
}

/// What checking that manifest came to, vouched for by an entry naming `keys`, against
/// `registry`.
async fn checked_against(
    name: &str,
    keys: Vec<Signer>,
    registry: std::sync::Arc<Registered>,
) -> Option<Result<Vec<Vouch>, Box<crate::error::Problem>>> {
    let manifest = manifest()?;
    let entry = entry(keys);
    let vouched = Vouched {
        entry: &entry,
        signed: "the lemonfiber-plugins catalogue key",
    };
    let ctx = crate::app::fixtures::ctx_at(name).with_registry(registry);
    Some(checked(&ctx, &manifest, Some(&from(&vouched)), &[]).await)
}

/// The identity an entry names beside its key.
fn identity() -> Signer {
    Signer::Identity {
        issuer: "https://token.actions.githubusercontent.com".to_owned(),
        subject: "https://github.com/lemonfiber/plugin-komga/.github/workflows/release.yml@refs/tags/v1.0.0".to_owned(),
    }
}

#[tokio::test]
async fn a_signature_no_named_key_holds_refuses_the_install() {
    let checked = checked_naming(
        "signing-refused",
        vec![Signer::Pem {
            pem: PEM.to_owned(),
        }],
    )
    .await;

    assert_eq!(
        checked.and_then(Result::err).map(|problem| problem.code),
        Some(crate::error::codes::plugin::UNSIGNED_AS_NAMED)
    );
}

#[tokio::test]
async fn a_signature_no_named_key_holds_beside_an_identity_with_no_attestation_refuses_the_install()
{
    let checked = checked_naming(
        "signing-identity",
        vec![
            Signer::Pem {
                pem: PEM.to_owned(),
            },
            identity(),
        ],
    )
    .await;

    assert_eq!(
        checked.and_then(Result::err).map(|problem| problem.code),
        Some(crate::error::codes::plugin::UNSIGNED_AS_NAMED)
    );
}

#[tokio::test]
async fn an_attestation_no_named_identity_holds_refuses_the_install_naming_why() {
    let registry = Registered::bundling(Ok(Vec::new()), Ok(vec!["not a bundle".to_owned()]));

    let checked = checked_against("signing-attested", vec![identity()], registry).await;

    let refused = checked.and_then(Result::err);
    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(crate::error::codes::plugin::UNSIGNED_AS_NAMED)
    );
    assert!(refused
        .and_then(|problem| problem.detail)
        .is_some_and(|detail| detail.contains("attestation 0 as komga's catalogue key 1")));
}

#[tokio::test]
async fn an_identity_named_for_an_image_with_no_attestation_leaves_it_unproven() {
    let registry = Registered::bundling(Ok(Vec::new()), Ok(Vec::new()));

    let checked = checked_against("signing-unattested", vec![identity()], registry).await;

    let held = checked.and_then(Result::ok).map(|images| {
        images
            .into_iter()
            .map(|one| one.held.as_str())
            .collect::<Vec<_>>()
    });
    assert_eq!(held, Some(vec!["unproven"]));
}

#[tokio::test]
async fn a_named_key_lemonfiber_does_not_read_refuses_the_install_before_any_image_is_checked() {
    let checked = checked_naming(
        "signing-unreadable",
        vec![Signer::Pem {
            pem: "not a key".to_owned(),
        }],
    )
    .await;

    assert_eq!(
        checked.and_then(Result::err).map(|problem| problem.code),
        Some(crate::error::codes::plugin::NAMED_KEY_UNREADABLE)
    );
}
