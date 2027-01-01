use lemonfiber_fixtures::registered::Registered;
use lemonfiber_ports::registry::{Built, Image, Offered, Statement, Unanswerable};
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};

use super::{Basis, Identity, Key, Named, P256_SPKI_PREFIX, Provenance, Vouched, either, held};

/// The image every case here is about.
fn kiosk() -> Image {
    Image::new(
        "docker.io/example/kiosk",
        "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945",
    )
}

/// What a registry serves as the thing that was signed.
fn payload(about: &str) -> String {
    format!(
        r#"{{"critical":{{"identity":{{"docker-reference":"docker.io/example/kiosk"}},"image":{{"docker-manifest-digest":"{about}"}},"type":"cosign container image signature"}},"optional":null}}"#
    )
}

/// The reason an answer gives, for the two that carry one.
///
/// A signed image has a key rather than a reason, so this says `None` for it —
/// which is a thing a case can assert, and better than a sentence invented here.
fn why(read: &Provenance) -> Option<&str> {
    match read {
        Provenance::Signed { .. } => None,
        Provenance::Unproven { why } | Provenance::Refused { why } => Some(why),
    }
}

/// One real keypair, and a signature it really made.
///
/// Generated rather than pinned. A fixture signature is a fixture of somebody's
/// key, and the property worth holding is that this build can tell a signature
/// that was made over these bytes from one that was not — which needs a signer,
/// not a recording of one.
///
/// `None` where this machine could not produce one at all. Every case below
/// asserts against what it built, so a signer that failed fails the case rather
/// than leaving it to pass over nothing.
fn signed(over: &str) -> Option<(Key, Vec<u8>)> {
    let rng = SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).ok()?;
    let pair =
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng).ok()?;
    let signature = pair.sign(&rng, over.as_bytes()).ok()?.as_ref().to_vec();
    let key = as_key("the operator's own", pair.public_key().as_ref())?;
    Some((key, signature))
}

/// The PEM an operator would hold, built around a point.
fn as_key(named: &str, point: &[u8]) -> Option<Key> {
    use base64::Engine as _;
    let mut der = P256_SPKI_PREFIX.to_vec();
    der.extend_from_slice(point);
    let body = base64::engine::general_purpose::STANDARD.encode(&der);
    let pem = format!("-----BEGIN PUBLIC KEY-----\n{body}\n-----END PUBLIC KEY-----\n");
    Key::from_pem(named, &pem).ok()
}

/// One signature offered over one payload, as a registry would hand it over.
fn offering(payload: &str, signature: Vec<u8>) -> Vec<Offered> {
    vec![Offered {
        payload: payload.to_owned(),
        signature,
        certified: None,
    }]
}

/// A signature over a payload about this image, made by a key we hold.
#[test]
fn a_signature_a_held_key_made_over_this_image_is_the_one_answer_that_says_so() {
    let about = payload(&kiosk().digest);
    let read = signed(&about)
        .map(|(key, signature)| held(&kiosk(), &Ok(offering(&about, signature)), &[key]));

    assert_eq!(
        read,
        Some(Provenance::Signed {
            by: "the operator's own".to_owned()
        })
    );
    assert!(read.as_ref().is_some_and(Provenance::is_signed));
    assert!(!read.as_ref().is_some_and(Provenance::refuses));
    assert_eq!(read.as_ref().map(Provenance::as_str), Some("signed"));
    assert_eq!(read.as_ref().and_then(why), None);
}

/// The floor: every way of not knowing lands on unproven, and none on signed.
///
/// This is the property the whole module is for. A verification that passed over
/// an answer it never got would be a supply-chain check reporting that an image
/// is vouched for because nobody was home to say otherwise — the cheapest
/// mistake in this repository, in the most expensive place to make it.
#[test]
fn nothing_that_established_nothing_is_ever_reported_as_signed() {
    let about = payload(&kiosk().digest);
    let ways = signed(&about)
        .map(|(key, signature)| {
            let unreachable: Result<Vec<Offered>, Unanswerable> =
                Err(Unanswerable::about(&kiosk(), "connection refused"));
            let nothing: Result<Vec<Offered>, Unanswerable> = Ok(Vec::new());
            let unchecked: Result<Vec<Offered>, Unanswerable> = Ok(offering(&about, signature));
            vec![
                (
                    "a registry nobody could reach",
                    held(&kiosk(), &unreachable, &[key]),
                ),
                ("a registry offering nothing", held(&kiosk(), &nothing, &[])),
                (
                    "a signature and no key to check it",
                    held(&kiosk(), &unchecked, &[]),
                ),
            ]
        })
        .unwrap_or_default();

    assert_eq!(ways.len(), 3, "the signer these cases need was not built");
    for (what, read) in ways {
        assert!(
            !read.is_signed(),
            "{what} was read as a signed image: {read:?}"
        );
        assert!(
            !read.refuses(),
            "{what} refused an image nobody has said anything against: {read:?}"
        );
        assert_eq!(read.as_str(), "unproven", "{what}");
    }
}

/// Each of the three says which image, and why, in its own words.
#[test]
fn every_answer_names_the_image_it_is_about() {
    let nothing: Result<Vec<Offered>, Unanswerable> = Ok(Vec::new());
    let read = held(&kiosk(), &nothing, &[]);
    let said = why(&read).unwrap_or_default();

    assert_eq!(read.as_str(), "unproven");
    assert!(said.contains("docker.io/example/kiosk"), "{said}");
    assert!(said.contains(&kiosk().digest), "{said}");
    assert!(said.contains("made no claim"), "{said}");
}

/// A signature that does not verify is refused, not reported as unproven.
#[test]
fn a_signature_no_held_key_made_is_refused() {
    let about = payload(&kiosk().digest);
    let read = signed(&about).zip(signed("something else entirely")).map(
        |((_, signature), (somebody_else, _))| {
            held(&kiosk(), &Ok(offering(&about, signature)), &[somebody_else])
        },
    );

    assert!(read.as_ref().is_some_and(Provenance::refuses), "{read:?}");
    assert!(!read.as_ref().is_some_and(Provenance::is_signed));
    let said = read.as_ref().and_then(why).unwrap_or_default();
    assert!(said.contains("docker.io/example/kiosk"), "{said}");
    assert!(said.contains("no key this build holds made it"), "{said}");
}

/// A signature really made, about a different image, vouches for nothing here.
///
/// The check that needs no key at all, and the one that would let any signed
/// image stand in for any other if it were left out.
#[test]
fn a_signature_about_another_image_is_refused_naming_both_digests() {
    let elsewhere = "sha256:0000000000000000000000000000000000000000000000000000000000000000";
    let about = payload(elsewhere);
    let read = signed(&about)
        .map(|(key, signature)| held(&kiosk(), &Ok(offering(&about, signature)), &[key]));

    assert!(read.as_ref().is_some_and(Provenance::refuses), "{read:?}");
    let said = read.as_ref().and_then(why).unwrap_or_default();
    assert!(said.contains(elsewhere), "names what it is about: {said}");
    assert!(said.contains(&kiosk().digest), "and what it is not: {said}");
}

/// A payload that is not a signing document at all is refused, not guessed at.
#[test]
fn a_payload_that_is_not_a_signing_document_is_refused() {
    let reads: Vec<(&str, Option<Provenance>)> = ["not json at all", r#"{"critical":{}}"#]
        .into_iter()
        .map(|nonsense| {
            let read = signed(nonsense)
                .map(|(key, signature)| held(&kiosk(), &Ok(offering(nonsense, signature)), &[key]));
            (nonsense, read)
        })
        .collect();

    assert_eq!(reads.len(), 2, "no payload was put in front of this");
    for (nonsense, read) in reads {
        assert!(
            read.as_ref().is_some_and(Provenance::refuses),
            "{nonsense} was not refused: {read:?}"
        );
    }
}

/// Several offered, one of which holds, is a signed image.
#[test]
fn one_signature_that_holds_among_several_is_enough() {
    let about = payload(&kiosk().digest);
    let read =
        signed(&about)
            .zip(signed("something else"))
            .map(|((key, signature), (_, wrong))| {
                let answer = Ok(vec![
                    Offered {
                        payload: about.clone(),
                        signature: wrong,
                        certified: None,
                    },
                    Offered {
                        payload: about.clone(),
                        signature,
                        certified: None,
                    },
                ]);
                held(&kiosk(), &answer, &[key])
            });

    assert!(read.as_ref().is_some_and(Provenance::is_signed), "{read:?}");
}

/// A manifest pinning one image, in the shape a plugin's source takes.
fn manifest() -> Option<lemonfiber_plugin::Manifest> {
    let text = format!(
        r#"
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

[[service]]
id          = "kiosk"
name        = "Kiosk"
image       = "docker.io/example/kiosk"
digest      = "{}"
tag         = "1.11.0"
criticality = "important"
"#,
        kiosk().digest
    );
    lemonfiber_plugin::Manifest::from_toml(&text).ok()
}

/// `keys` and `identities` named for the service `service`.
fn naming(
    service: &str,
    keys: Vec<Key>,
    identities: Vec<Identity>,
) -> std::collections::BTreeMap<String, Named> {
    std::iter::once((service.to_owned(), Named { keys, identities })).collect()
}

/// The fixture manifest read against a scripted registry, after a case shapes it.
///
/// `None` only where the fixture itself stopped reading. Each case asserts on
/// what came back rather than on an unwrapped value, so a fixture that broke
/// fails the case instead of leaving it to pass over nothing.
async fn read(
    shape: impl FnOnce(&mut lemonfiber_plugin::Manifest),
    keys: &[Key],
    asking: &Registered,
) -> Option<Vouched> {
    let mut one = manifest()?;
    shape(&mut one);
    Some(super::vouched(&one, keys, asking).await)
}

#[tokio::test]
async fn an_image_nobody_signed_does_not_stop_an_install() {
    let asking = Registered::offering(Ok(Vec::new()));
    let read = read(|_| (), &[], &asking).await;

    assert_eq!(
        read.as_ref().map(|one| one.installable),
        Some(true),
        "an unsigned image refused an install: {read:?}"
    );
    assert_eq!(read.as_ref().map(|one| one.images.len()), Some(1));
    assert_eq!(
        read.as_ref()
            .and_then(|one| one.images.first())
            .map(|one| one.held.as_str()),
        Some("unproven")
    );
}

/// The fixture plugin read against a registry offering one signature we made.
async fn offered_for(about: &str) -> Option<Vouched> {
    let (key, signature) = signed(about)?;
    let asking = Registered::offering(Ok(offering(about, signature)));
    read(|_| (), &[key], &asking).await
}

#[tokio::test]
async fn an_image_whose_signature_does_not_hold_stops_one() {
    let about = payload("sha256:0000000000000000000000000000000000000000000000000000000000000000");
    let asked = offered_for(&about).await;

    assert_eq!(
        asked.as_ref().map(|one| one.installable),
        Some(false),
        "a refused image did not stop an install: {asked:?}"
    );
}

/// The fixture plugin, its service saying it is built on kiosk 1.11.0, read against a
/// registry answering its build provenance with `building`.
async fn built_on(building: Result<Built, &str>) -> Option<Vouched> {
    let asking = Registered::attesting(building);
    read(
        |one| {
            if let Some(service) = one.services.first_mut() {
                service.built_on = Some(lemonfiber_plugin::BuiltOn {
                    image: "example/kiosk".to_owned(),
                    release: "1.11.0".to_owned(),
                });
            }
        },
        &[],
        &asking,
    )
    .await
}

/// What the read of `vouched`'s one image makes of what it is built on, and whether it
/// may be installed.
fn based(vouched: Option<&Vouched>) -> Option<(Option<&str>, bool)> {
    let vouched = vouched?;
    let basis = vouched
        .images
        .first()?
        .built_on
        .as_ref()
        .map(|built_on| match built_on.held {
            Basis::Recorded { .. } => "recorded",
            Basis::Unproven { .. } => "unproven",
            Basis::Refused { .. } => "refused",
        });
    Some((basis, vouched.installable))
}

#[tokio::test]
async fn an_upstream_the_build_is_recorded_starting_from_does_not_stop_an_install() {
    let digest = kiosk().digest;
    let base = "504a44d7d74bd2bc28a66afc4774912fc21223ca8a67734af1c54ab2f999b489";
    let statement = Statement {
        attests: digest.clone(),
        body: format!(
            r#"{{"subject":[{{"digest":{{"sha256":"{}"}}}}],"predicate":{{"materials":[{{"uri":"pkg:docker/example/kiosk@1.11.0","digest":{{"sha256":"{base}"}}}}]}}}}"#,
            digest.trim_start_matches("sha256:")
        ),
    };
    let recorded = built_on(Ok(Built {
        images: vec![digest],
        statements: vec![statement],
        beyond: None,
    }))
    .await;
    assert_eq!(based(recorded.as_ref()), Some((Some("recorded"), true)));
}

#[tokio::test]
async fn an_upstream_the_build_is_not_recorded_starting_from_stops_an_install() {
    let unrecorded = built_on(Ok(Built {
        images: vec![kiosk().digest],
        statements: Vec::new(),
        beyond: None,
    }))
    .await;
    assert_eq!(based(unrecorded.as_ref()), Some((Some("refused"), false)));
    let unasked = built_on(Err("connection refused")).await;
    assert_eq!(based(unasked.as_ref()), Some((Some("unproven"), true)));
}

#[tokio::test]
async fn a_service_saying_nothing_of_what_it_is_built_on_is_asked_nothing_of_it() {
    let asking = Registered::attesting(Err("never asked"));
    let read = read(|_| (), &[], &asking).await;
    assert_eq!(based(read.as_ref()), Some((None, true)));
}

/// A plugin pinning nothing has had nothing established about it.
///
/// The floor at the other end: a read over no image at all would otherwise report
/// that nothing said about these images stops an install, which is true and about
/// nothing.
#[tokio::test]
async fn a_plugin_that_pins_no_image_is_not_read_as_one_nobody_objects_to() {
    let asking = Registered::offering(Ok(Vec::new()));
    let read = read(|one| one.services.clear(), &[], &asking).await;

    assert_eq!(read.as_ref().map(|one| one.images.is_empty()), Some(true));
    assert_eq!(
        read.as_ref().map(|one| one.installable),
        Some(false),
        "a plugin pinning no image was read as one nobody objects to: {read:?}"
    );
}

/// A key this build cannot read is told so, rather than read as sixty-five bytes.
#[test]
fn a_key_that_is_not_a_p256_public_key_is_refused_by_name() {
    use base64::Engine as _;
    let short = base64::engine::general_purpose::STANDARD.encode([0_u8; 8]);
    for (what, pem) in [
        (
            "nothing between the markers",
            "-----BEGIN PUBLIC KEY-----\n-----END PUBLIC KEY-----\n".to_owned(),
        ),
        (
            "not base64",
            "-----BEGIN PUBLIC KEY-----\n!!!!\n-----END PUBLIC KEY-----\n".to_owned(),
        ),
        (
            "the wrong wrapper",
            format!("-----BEGIN PUBLIC KEY-----\n{short}\n-----END PUBLIC KEY-----\n"),
        ),
    ] {
        let refused = Key::from_pem("theirs", &pem);
        assert!(refused.is_err(), "{what} was read as a key");
        let said = refused.err().map(|one| one.to_string()).unwrap_or_default();
        assert!(said.contains("theirs"), "{what}: {said}");
        assert!(said.contains("P-256"), "{what}: {said}");
    }
}

/// What an install's read of the fixture plugin makes of each image, against a registry
/// offering one signature over a payload about it, made by a key generated here; `holding`
/// says whether that key is among those named, and its service says it is built on an
/// upstream.
async fn installing(holding: bool) -> Option<(Vec<&'static str>, bool, Vec<Image>)> {
    let about = payload(&kiosk().digest);
    let (key, signature) = signed(&about)?;
    let (other, _) = signed(&about)?;
    let asking = Registered::offering(Ok(offering(&about, signature)));
    let mut one = manifest()?;
    if let Some(service) = one.services.first_mut() {
        service.built_on = Some(lemonfiber_plugin::BuiltOn {
            image: "example/kiosk".to_owned(),
            release: "1.11.0".to_owned(),
        });
    }
    let named = if holding { key } else { other };
    let images = super::signed_by(
        &one,
        &naming("kiosk", vec![named], Vec::new()),
        asking.as_ref(),
    )
    .await;
    Some((
        images.iter().map(|image| image.held.as_str()).collect(),
        images.iter().all(|image| image.built_on.is_none()),
        asking.inspected(),
    ))
}

/// An install asks each image's signatures alone: what a service says it is built on is
/// `plugin provenance`'s read, and asking it would put a second question to the registry
/// that decides nothing about the install.
#[tokio::test]
async fn an_install_asks_the_signatures_alone_and_a_named_key_signs_the_image() {
    assert_eq!(
        installing(true).await,
        Some((vec!["signed"], true, Vec::new()))
    );
}

/// A signature offered that no named key made refuses the image an install pins.
#[tokio::test]
async fn an_install_refuses_an_image_whose_signature_no_named_key_made() {
    assert_eq!(
        installing(false).await,
        Some((vec!["refused"], true, Vec::new()))
    );
}

/// With no key named, an offered signature establishes nothing either way.
#[tokio::test]
async fn an_install_with_no_key_named_leaves_a_signed_image_unproven() {
    let about = payload(&kiosk().digest);
    let read = match (signed(&about), manifest()) {
        (Some((_, signature)), Some(one)) => {
            let asking = Registered::offering(Ok(offering(&about, signature)));
            Some(
                super::signed_by(&one, &std::collections::BTreeMap::new(), asking.as_ref())
                    .await
                    .iter()
                    .map(|image| image.held.as_str())
                    .collect::<Vec<_>>(),
            )
        }
        _ => None,
    };

    assert_eq!(read, Some(vec!["unproven"]));
}

/// A key named for another service vouches for nothing this service runs, however
/// truly it signed the image.
#[tokio::test]
async fn an_image_is_checked_only_against_those_named_for_the_service_that_runs_it() {
    let about = payload(&kiosk().digest);
    let read = match (signed(&about), manifest()) {
        (Some((key, signature)), Some(one)) => {
            let asking = Registered::offering(Ok(offering(&about, signature)));
            let mut answers = Vec::new();
            for service in ["kiosk", "kiosk-sidecar"] {
                let named = naming(service, vec![key.clone()], Vec::new());
                answers.extend(
                    super::signed_by(&one, &named, asking.as_ref())
                        .await
                        .iter()
                        .map(|image| image.held.as_str()),
                );
            }
            Some(answers)
        }
        _ => None,
    };

    assert_eq!(read, Some(vec!["signed", "unproven"]));
}

#[test]
fn what_a_signed_image_rests_on_is_the_key_it_verified_against() {
    let signed = Provenance::Signed {
        by: "kiosk's catalogue key 1".to_owned(),
    };

    assert_eq!(signed.why(), "kiosk's catalogue key 1");
}

/// Signed where either read is, else refused where either is, else unproven for both
/// their reasons.
#[test]
fn a_signature_and_an_attestation_together_say_what_the_stronger_of_them_says() {
    let signed = || Provenance::Signed {
        by: "a key".to_owned(),
    };
    let refused = |why: &str| Provenance::Refused {
        why: why.to_owned(),
    };
    let unproven = |why: &str| Provenance::Unproven {
        why: why.to_owned(),
    };

    assert_eq!(either(refused("r"), signed()), signed());
    assert_eq!(either(signed(), refused("r")), signed());
    assert_eq!(either(refused("r"), refused("s")), refused("r; and s"));
    assert_eq!(either(refused("r"), unproven("u")), refused("r; and u"));
    assert_eq!(either(unproven("u"), refused("r")), refused("r; and u"));
    assert_eq!(either(unproven("u"), unproven("v")), unproven("u; and v"));
}

/// An identity named beside no key asks the image's attestations, and one that is not a
/// bundle refuses it.
#[tokio::test]
async fn an_install_naming_an_identity_asks_the_attestations_too() {
    let asking = Registered::bundling(Ok(Vec::new()), Ok(vec!["not a bundle".to_owned()]));
    let release = Identity {
        named: "kiosk's catalogue key 1".to_owned(),
        issuer: "https://token.actions.githubusercontent.com".to_owned(),
        subject: "https://github.com/example/kiosk/.github/workflows/release.yml@refs/tags/1.11.0"
            .to_owned(),
        repository: "https://github.com/example/kiosk".to_owned(),
    };
    let read = match manifest() {
        Some(one) => Some(
            super::signed_by(
                &one,
                &naming("kiosk", Vec::new(), vec![release]),
                asking.as_ref(),
            )
            .await
            .iter()
            .map(|image| image.held.as_str())
            .collect::<Vec<_>>(),
        ),
        None => None,
    };

    assert_eq!(read, Some(vec!["refused"]));
}
