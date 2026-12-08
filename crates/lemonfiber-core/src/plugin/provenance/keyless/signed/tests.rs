use base64::Engine as _;
use serde_json::Value;

use super::super::tests::{claimed, BASE64, ISSUER};
use super::super::{certified_by, Identity};
use super::{hashed, unhexed};
use crate::plugin::Provenance;
use lemonfiber_ports::registry::{Certified, Image, Offered};

/// Flux's source-controller release signature, a cosign keyless signature made on GitHub
/// Actions, with its certificate and its log's promise.
const COSIGN: &str = include_str!("../flux.signature.json");

/// The image Flux's signature is about.
const COSIGN_IMAGE: (&str, &str) = (
    "ghcr.io/fluxcd/source-controller",
    "sha256:3c5f0f022f990ffc0daf00e5b199548fc0fa6e7119e972318f0267081a332963",
);

/// cosign's own release signature, made by a Google account, whose certificate names no
/// repository.
const UNBUILT: &str = include_str!("../cosign.signature.json");

/// The identity that made Flux's signature.
fn cosign_identity() -> Identity {
    Identity {
        named: "Flux's release identity".to_owned(),
        ..claimed(
            ISSUER,
            "https://github.com/fluxcd/source-controller/.github/workflows/release.yml@refs/tags/v1.4.1",
            "https://github.com/fluxcd/source-controller",
        )
    }
}

/// Flux's signature as a registry offers it, with the field at `pointer` of the fixture
/// replaced by `with`.
fn cosign_with(pointer: &str, with: Value) -> Option<Offered> {
    offered_from(COSIGN, pointer, with)
}

/// The signature `fixture` holds as a registry offers it, with the field at `pointer`
/// replaced by `with`.
fn offered_from(fixture: &str, pointer: &str, with: Value) -> Option<Offered> {
    let mut read: Value = serde_json::from_str(fixture).ok()?;
    if !pointer.is_empty() {
        *read.pointer_mut(pointer)? = with;
    }
    let text = |field: &str| read.get(field).and_then(Value::as_str).map(str::to_owned);
    Some(Offered {
        payload: text("payload")?,
        signature: BASE64.decode(text("signature")?).ok()?,
        certified: text("certificate").map(|certificate| Certified {
            certificate,
            logged: text("logged"),
        }),
    })
}

/// cosign's signature with the promised entry's field at `pointer` replaced by `with`.
fn promised_with(pointer: &str, with: Value) -> Option<Offered> {
    let mut promise: Value =
        serde_json::from_str(&cosign_with("", Value::Null)?.certified?.logged?).ok()?;
    *promise.pointer_mut(pointer)? = with;
    cosign_with("/logged", Value::from(promise.to_string()))
}

/// What `offered` makes of Flux's image against Flux's identity.
fn cosign_read(offered: Option<Offered>) -> Option<Provenance> {
    let image = Image::new(COSIGN_IMAGE.0, COSIGN_IMAGE.1);
    offered.map(|one| certified_by(&image, &Ok(vec![one]), &[cosign_identity()]))
}

/// The reason `read` gives, where it refuses.
fn refused_for(read: Option<Provenance>) -> Option<String> {
    read.filter(Provenance::refuses)
        .map(|read| read.why().to_owned())
}

/// Flux's keyless signature holds for its image and the identity that made it.
#[test]
fn a_keyless_signature_holds_for_its_image_and_the_identity_that_made_it() {
    assert_eq!(
        cosign_read(cosign_with("", Value::Null)),
        Some(Provenance::Signed {
            by: "Flux's release identity".to_owned()
        })
    );
}

/// A keyless signature whose certificate names no repository the build ran in holds for
/// no identity, however exactly its issuer and subject are named.
#[test]
fn a_keyless_signature_naming_no_repository_is_refused() {
    let image = Image::new(
        "ghcr.io/sigstore/cosign/cosign",
        "sha256:b03690aa52bfe94054187142fba24dc54137650682810633901767d8a3e15b31",
    );
    let identity = claimed(
        "https://accounts.google.com",
        "keyless@projectsigstore.iam.gserviceaccount.com",
        "https://github.com/sigstore/cosign",
    );
    let said = refused_for(
        offered_from(UNBUILT, "", Value::Null)
            .map(|one| certified_by(&image, &Ok(vec![one]), &[identity])),
    );
    assert!(
        said.as_ref()
            .is_some_and(|said| said.contains("does not say which repository the build ran in")),
        "{said:?}"
    );
}

/// Each way a keyless signature does not hold refuses it, saying which.
#[test]
fn a_keyless_signature_that_does_not_hold_is_refused_saying_why() {
    let other = r#"{"critical":{"image":{"docker-manifest-digest":"sha256:00"}}}"#;
    let moved = Value::from(1_727_368_281_i64);
    let cases = [
        (
            cosign_with("/payload", Value::from(other)),
            "its signature is not its certificate's",
        ),
        (
            cosign_with("/logged", Value::Null),
            "it carries no entry of the transparency log",
        ),
        (
            cosign_with("/logged", Value::from("not json")),
            "its log entry is not readable",
        ),
        (
            cosign_with("/certificate", Value::from("not pem!")),
            "its certificate is not PEM",
        ),
        (
            cosign_with(
                "/certificate",
                Value::from(
                    "-----BEGIN CERTIFICATE-----\nbm90IGRlcg==\n-----END CERTIFICATE-----\n",
                ),
            ),
            "its certificate is not readable",
        ),
        (
            promised_with("/Payload/integratedTime", moved),
            "the log did not sign the entry it carries",
        ),
        (
            promised_with("/Payload/logID", Value::from("zz")),
            "its log names no key",
        ),
    ];
    for (offered, why) in cases {
        let said = refused_for(cosign_read(offered));
        assert!(
            said.as_ref().is_some_and(|said| said.contains(why)),
            "{why}: {said:?}"
        );
    }
}

/// A signature carrying no certificate is no keyless signature, and an identity named for
/// it finds nothing to check.
#[test]
fn a_signature_with_no_certificate_is_not_read_as_keyless() {
    let read = cosign_with("/certificate", Value::Null).map(|offered| {
        certified_by(
            &Image::new(COSIGN_IMAGE.0, COSIGN_IMAGE.1),
            &Ok(vec![offered]),
            &[cosign_identity()],
        )
    });
    assert_eq!(read.as_ref().map(Provenance::as_str), Some("unproven"));
    assert!(read.is_some_and(|read| read.why().contains("offers no keyless signature")));
}

/// The entry the log signed must be a `hashedrekord` for this payload, this signature and
/// this certificate.
#[test]
fn a_hashedrekord_entry_is_bound_to_its_signature() {
    let read = cosign_with("", Value::Null).and_then(|offered| {
        let promise: Value =
            serde_json::from_str(offered.certified.as_ref()?.logged.as_ref()?).ok()?;
        let body: Value = BASE64
            .decode(promise.pointer("/Payload/body")?.as_str()?)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())?;
        let leaf = super::super::logged::unarmoured(&offered.certified.as_ref()?.certificate)?;
        let with = |pointer: &str, to: Value| {
            let mut changed = body.clone();
            *changed.pointer_mut(pointer)? = to;
            Some(BASE64.encode(changed.to_string()))
        };
        Some([
            hashed(&BASE64.encode(body.to_string()), &offered, &leaf),
            hashed(&with("/kind", Value::from("rekord"))?, &offered, &leaf),
            hashed(
                &with("/spec/data/hash/value", Value::from("00"))?,
                &offered,
                &leaf,
            ),
            hashed(
                &with("/spec/signature/content", Value::from("AAAA"))?,
                &offered,
                &leaf,
            ),
            hashed(
                &BASE64.encode(body.to_string()),
                &offered,
                b"another certificate",
            ),
            hashed("not base64", &offered, &leaf),
        ])
    });
    assert_eq!(
        read,
        Some([
            Ok(()),
            Err("its log entry is of kind rekord 0.0.1 rather than hashedrekord 0.0.1".to_owned()),
            Err("its log entry is for another payload".to_owned()),
            Err("its log entry is for another signature or certificate".to_owned()),
            Err("its log entry is for another signature or certificate".to_owned()),
            Err("its log entry's body is not readable".to_owned()),
        ])
    );
}

/// Hex in either case, an even number of digits and nothing else.
#[test]
fn hex_is_read_in_pairs_of_digits() {
    assert_eq!(unhexed("c0D2"), Some(vec![0xc0, 0xd2]));
    assert_eq!(unhexed("c0d"), None);
    assert_eq!(unhexed("zz"), None);
    assert_eq!(unhexed(""), Some(Vec::new()));
}
