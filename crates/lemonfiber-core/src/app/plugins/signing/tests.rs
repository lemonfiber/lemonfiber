use crate::plugin::catalogue::Entry;
use crate::plugin::{Keyed, Provenance, Signer, Vouch};
use lemonfiber_fixtures::registered::Registered;

use super::super::fetching::{Fetched, Vouched};
use super::{Naming, checked, chosen, named, unsigned};

/// A P-256 public key's shape, as an entry carries it: the wrapper the curve fixes and a
/// point.
const PEM: &str = "-----BEGIN PUBLIC KEY-----\nMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEAQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyAhIiMkJSYnKCkqKywtLi8wMTIzNDU2Nzg5Ojs8PT4/QA==\n-----END PUBLIC KEY-----\n";

fn entry(keys: Vec<Keyed>) -> Entry {
    Entry {
        id: "kiosk".to_owned(),
        origin: "https://example.org/plugin-kiosk".to_owned(),
        revision: "8fa05ba718f70624f2c122f8c0371d47e6c90d0e".to_owned(),
        keys,
        ..Entry::default()
    }
}

fn from<'a>(vouched: Option<&'a Vouched<'a>>, pinned: Option<&'a [Keyed]>) -> Fetched<'a> {
    Fetched {
        url: "https://example.org/plugin-kiosk",
        commit: "8fa05ba718f70624f2c122f8c0371d47e6c90d0e",
        vouched,
        pinned,
    }
}

fn pem() -> Signer {
    Signer::Pem {
        pem: PEM.to_owned(),
    }
}

/// The identity an entry names beside its key.
fn identity() -> Signer {
    Signer::Identity {
        issuer: "https://token.actions.githubusercontent.com".to_owned(),
        subject: "https://github.com/lemonfiber/plugin-kiosk/.github/workflows/release.yml@refs/tags/v1.0.0".to_owned(),
        repository: "https://github.com/lemonfiber/plugin-kiosk".to_owned(),
    }
}

/// `signer` named for the image of the service `service`.
fn keyed(service: &str, signer: Signer) -> Keyed {
    Keyed {
        service: service.to_owned(),
        signer,
    }
}

/// Each service's id, the names of its keys and the names of its identities.
type Names = Vec<(String, Vec<String>, Vec<String>)>;

/// What each service of a manifest declaring `services` is named, by its id: the names of
/// its keys and of its identities.
fn names(services: &[&str], naming: Naming<'_>) -> Option<Result<Names, crate::error::Code>> {
    let manifest = manifest(services)?;
    Some(
        named(&manifest, naming)
            .map(|named| {
                named
                    .into_iter()
                    .map(|(service, one)| {
                        (
                            service,
                            one.keys.into_iter().map(|key| key.named).collect(),
                            one.identities
                                .into_iter()
                                .map(|identity| identity.named)
                                .collect(),
                        )
                    })
                    .collect()
            })
            .map_err(|problem| problem.code),
    )
}

#[test]
fn a_plugin_from_a_source_the_operator_names_is_checked_against_their_keys_for_every_image() {
    let operator = [pem()];

    let named = names(&["kiosk", "kiosk-sidecar"], chosen(None, &operator));

    let key = || vec!["kiosk's named key 1".to_owned()];
    assert_eq!(
        named,
        Some(Ok(vec![
            ("kiosk".to_owned(), key(), Vec::new()),
            ("kiosk-sidecar".to_owned(), key(), Vec::new()),
        ]))
    );
}

#[test]
fn a_plugin_from_a_source_the_operator_names_without_a_key_is_checked_against_none() {
    assert_eq!(chosen(None, &[]), Naming::Every(&[]));
}

#[test]
fn a_catalogue_plugin_is_checked_against_its_entry_and_never_the_operators_keys() {
    let entry = entry(Vec::new());
    let vouched = Vouched {
        entry: &entry,
        signed: "the lemonfiber-plugins catalogue key",
    };
    let operator = [pem()];

    let fetched = from(Some(&vouched), None);

    assert_eq!(
        chosen(Some(&fetched), &operator),
        Naming::Each(&[], "catalogue")
    );
}

#[test]
fn a_plugin_the_bundle_installs_is_checked_against_its_pin_and_never_the_operators_keys() {
    let pinned = [keyed("kiosk", identity())];
    let operator = [pem()];

    let fetched = from(None, Some(pinned.as_slice()));

    assert_eq!(
        chosen(Some(&fetched), &operator),
        Naming::Each(&pinned, "bundle")
    );
}

#[test]
fn each_key_and_identity_the_entry_names_is_read_as_what_it_is_for_its_service_alone() {
    let entry = entry(vec![
        keyed("kiosk", pem()),
        keyed("kiosk-sidecar", identity()),
    ]);
    let vouched = Vouched {
        entry: &entry,
        signed: "the lemonfiber-plugins catalogue key",
    };

    let fetched = from(Some(&vouched), None);
    let named = names(&["kiosk", "kiosk-sidecar"], chosen(Some(&fetched), &[]));

    assert_eq!(
        named,
        Some(Ok(vec![
            (
                "kiosk".to_owned(),
                vec!["kiosk's catalogue key 1".to_owned()],
                Vec::new()
            ),
            (
                "kiosk-sidecar".to_owned(),
                Vec::new(),
                vec!["kiosk's catalogue key 2".to_owned()]
            ),
        ]))
    );
}

#[test]
fn a_key_named_that_is_not_one_lemonfiber_reads_refuses_the_install() {
    let keys = [keyed(
        "kiosk",
        Signer::Pem {
            pem: "not a key".to_owned(),
        },
    )];

    let named = names(&["kiosk"], Naming::Each(&keys, "catalogue"));

    assert_eq!(
        named,
        Some(Err(crate::error::codes::plugin::NAMED_KEY_UNREADABLE))
    );
}

#[test]
fn a_key_named_for_a_service_the_plugin_does_not_declare_refuses_the_install_naming_both() {
    let keys = [keyed("kiosk", pem()), keyed("kavita", identity())];
    let Some(manifest) = manifest(&["kiosk"]) else {
        unreachable!("the fixture manifest reads");
    };

    let refused = named(&manifest, Naming::Each(&keys, "bundle")).err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(crate::error::codes::plugin::KEY_FOR_UNDECLARED)
    );
    assert_eq!(
        refused.map(|problem| problem.summary),
        Some(
            "kiosk's bundle key 2 is named for service kavita, which kiosk does not declare"
                .to_owned()
        )
    );
}

#[test]
fn a_signature_that_does_not_hold_is_refused_naming_the_service_the_image_and_why() {
    let refused = Vouch {
        service: "kiosk".to_owned(),
        image: "docker.io/example/kiosk".to_owned(),
        digest: "sha256:4f53".to_owned(),
        held: Provenance::Refused {
            why: "no key named made it".to_owned(),
        },
        built_on: None,
    };

    let problem = unsigned("kiosk", &refused);

    assert_eq!(problem.code, crate::error::codes::plugin::UNSIGNED_AS_NAMED);
    assert!(
        problem.summary.contains("kiosk service"),
        "{}",
        problem.summary
    );
    assert_eq!(
        problem.detail.as_deref(),
        Some("docker.io/example/kiosk@sha256:4f53: no key named made it")
    );
}

/// A manifest pinning one image for each of `services`, in the shape a plugin's source
/// takes.
fn manifest(services: &[&str]) -> Option<lemonfiber_plugin::Manifest> {
    use std::fmt::Write as _;

    let mut text = r#"
schema_version = 1

[plugin]
id          = "kiosk"
name        = "Kiosk"
version     = "1.2.0"
description = "Reads your comics on any browser"
without_it  = "Files on disk, no way to read them"
upstream    = "https://github.com/example/kiosk"
license     = "MIT"
forms       = ["library"]

"#
    .to_owned();
    for service in services {
        let _ = write!(
            text,
            r#"
[[service]]
id          = "{service}"
name        = "Kiosk"
image       = "docker.io/gotson/{service}"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.11.0"
criticality = "important"
"#
        );
    }
    lemonfiber_plugin::Manifest::from_toml(&text).ok()
}

/// What checking that manifest came to, vouched for by an entry naming `keys` for its
/// image, against a registry offering one signature no key holds and no attestation.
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
    let manifest = manifest(&["kiosk"])?;
    let entry = entry(
        keys.into_iter()
            .map(|signer| keyed("kiosk", signer))
            .collect(),
    );
    let vouched = Vouched {
        entry: &entry,
        signed: "the lemonfiber-plugins catalogue key",
    };
    let ctx = crate::app::fixtures::ctx_at(name).with_registry(registry);
    Some(checked(&ctx, &manifest, Some(&from(Some(&vouched), None)), &[]).await)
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
    assert!(
        refused
            .and_then(|problem| problem.detail)
            .is_some_and(|detail| detail.contains("attestation 0 as kiosk's catalogue key 1"))
    );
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

#[tokio::test]
async fn an_attestation_the_bundles_pinned_identity_does_not_hold_refuses_the_install() {
    let registry = Registered::bundling(Ok(Vec::new()), Ok(vec!["not a bundle".to_owned()]));
    let pinned = [keyed("kiosk", identity())];
    let ctx = crate::app::fixtures::ctx_at("signing-pinned").with_registry(registry);

    let refused = match manifest(&["kiosk"]) {
        Some(manifest) => checked(
            &ctx,
            &manifest,
            Some(&from(None, Some(pinned.as_slice()))),
            &[],
        )
        .await
        .err(),
        None => None,
    };

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(crate::error::codes::plugin::UNSIGNED_AS_NAMED)
    );
    assert!(
        refused
            .and_then(|problem| problem.detail)
            .is_some_and(|detail| detail.contains("attestation 0 as kiosk's bundle key 1"))
    );
}
