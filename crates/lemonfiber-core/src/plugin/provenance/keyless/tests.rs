use base64::Engine as _;
use rcgen::string::Ia5String;
use rcgen::{CertificateParams, CustomExtension, ExtendedKeyUsagePurpose, KeyPair, SanType};
use serde_json::Value;
use x509_parser::prelude::{FromDer, X509Certificate};

use super::identified::{named, utf8_string};
use super::logged::bound;
use super::signed::{hashed, unhexed};
use super::{
    about, attested, attested_by, attested_under, certified_by, root_of, Identity, Root, Window,
    TRUSTED_ROOT,
};
use crate::plugin::Provenance;
use lemonfiber_ports::registry::{Certified, Image, Offered, Unanswerable};

/// The GitHub attestation of fence's release image.
const FENCE: &str = include_str!("fence.bundle.json");

/// The image fence's attestation is about.
const DIGEST: &str = "sha256:576d29f760265a306268de7db049e4f382b3e866c4c4553872ed0f91c563a378";

/// The issuer of every GitHub Actions identity.
const ISSUER: &str = "https://token.actions.githubusercontent.com";

/// The workflow, at the commit, that made fence's attestation.
const SUBJECT: &str = "https://github.com/lemonfiber/spec/.github/workflows/rust-service-release.yml@f1e8607823e36a986e7f6eb2a9a1482d3016eed0";

/// When the log took fence's attestation, in seconds since the epoch.
const TAKEN: i64 = 1_796_502_751;

/// Standard base64.
const BASE64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// fence's attestation, read against the digest and identity it is for.
fn fence(bundle: &str) -> Result<(), String> {
    attested(bundle, DIGEST, ISSUER, SUBJECT)
}

/// fence's attestation with the value at `pointer` replaced by `with`.
fn edited(pointer: &str, with: Value) -> Option<String> {
    let mut bundle: Value = serde_json::from_str(FENCE).ok()?;
    *bundle.pointer_mut(pointer)? = with;
    Some(bundle.to_string())
}

/// The string at `pointer` in fence's attestation.
fn read(pointer: &str) -> Option<String> {
    let bundle: Value = serde_json::from_str(FENCE).ok()?;
    bundle.pointer(pointer)?.as_str().map(str::to_owned)
}

/// The trust root with the value at `pointer` replaced by `with`.
fn rooted(pointer: &str, with: Value) -> Option<Root> {
    let mut root: Value = serde_json::from_str(TRUSTED_ROOT).ok()?;
    *root.pointer_mut(pointer)? = with;
    serde_json::from_value(root).ok()
}

/// fence's attestation read under `root`.
fn fence_under(root: &Root) -> Result<(), String> {
    attested_under(root, FENCE, DIGEST, (ISSUER, SUBJECT))
}

/// A certificate for `subjects`, signing code where `signs_code`, naming its issuer in the
/// extensions given.
fn issued(
    subjects: Vec<SanType>,
    signs_code: bool,
    extensions: Vec<CustomExtension>,
) -> Option<Vec<u8>> {
    let mut params = CertificateParams::default();
    params.subject_alt_names = subjects;
    if signs_code {
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::CodeSigning];
    }
    params.custom_extensions = extensions;
    let key = KeyPair::generate().ok()?;
    Some(params.self_signed(&key).ok()?.der().to_vec())
}

/// Whether the certificate `der` holds names exactly `issuer` and `subject`.
fn named_in(der: &[u8], issuer: &str, subject: &str) -> Option<Result<(), String>> {
    let (_, certificate) = X509Certificate::from_der(der).ok()?;
    Some(named(&certificate, issuer, subject))
}

/// The issuer extension Fulcio wrote before its DER form, as raw text.
fn raw_issuer(issuer: &str) -> CustomExtension {
    CustomExtension::from_oid_content(&[1, 3, 6, 1, 4, 1, 57264, 1, 1], issuer.as_bytes().to_vec())
}

/// fence's attestation holds for fence's image and the workflow that made it.
#[test]
fn an_attestation_holds_for_its_image_and_exactly_the_identity_that_made_it() {
    assert_eq!(fence(FENCE), Ok(()));
}

/// Another image's digest is refused, as is a digest that is not SHA-256.
#[test]
fn an_attestation_says_nothing_about_another_image() {
    let other = "sha256:0000000000000000000000000000000000000000000000000000000000000000";
    assert_eq!(
        attested(FENCE, other, ISSUER, SUBJECT),
        Err(format!("its statement is not about {other}"))
    );
    assert_eq!(
        attested(FENCE, "sha512:00", ISSUER, SUBJECT),
        Err("sha512:00 is not a SHA-256 digest".to_owned())
    );
}

/// The same workflow at another ref, the workflow without a ref, and another issuer are
/// each another identity.
#[test]
fn an_identity_matches_exactly_or_not_at_all() {
    let at_main = "https://github.com/lemonfiber/spec/.github/workflows/rust-service-release.yml@refs/heads/main";
    let unpinned = "https://github.com/lemonfiber/spec/.github/workflows/rust-service-release.yml";
    for subject in [at_main, unpinned] {
        assert_eq!(
            attested(FENCE, DIGEST, ISSUER, subject),
            Err(format!(
                "its certificate was issued to {SUBJECT} rather than to {subject}"
            ))
        );
    }
    let slashed = "https://token.actions.githubusercontent.com/";
    assert_eq!(
        attested(FENCE, DIGEST, slashed, SUBJECT),
        Err(format!(
            "its certificate was issued on {ISSUER}'s word rather than {slashed}'s"
        ))
    );
}

/// A statement about another image, under the original signature, is refused for the
/// signature rather than read for the image it now names.
#[test]
fn a_payload_changed_after_signing_is_not_the_certificates() {
    let other = "1111111111111111111111111111111111111111111111111111111111111111";
    let changed = read("/dsseEnvelope/payload")
        .and_then(|payload| BASE64.decode(payload).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .zip(DIGEST.strip_prefix("sha256:"))
        .map(|(statement, hex)| statement.replace(hex, other))
        .and_then(|statement| {
            edited(
                "/dsseEnvelope/payload",
                Value::from(BASE64.encode(statement)),
            )
        });
    assert_eq!(
        changed.map(|bundle| attested(&bundle, &format!("sha256:{other}"), ISSUER, SUBJECT)),
        Some(Err(
            "its envelope's signature is not its certificate's".to_owned()
        ))
    );
}

/// A signature with one bit changed is not the certificate's.
#[test]
fn a_changed_signature_is_not_the_certificates() {
    let changed = read("/dsseEnvelope/signatures/0/sig")
        .and_then(|sig| BASE64.decode(sig).ok())
        .and_then(|mut bytes| {
            let last = bytes.last_mut()?;
            *last ^= 1;
            Some(BASE64.encode(bytes))
        })
        .and_then(|sig| edited("/dsseEnvelope/signatures/0/sig", Value::from(sig)));
    assert_eq!(
        changed.map(|bundle| fence(&bundle)),
        Some(Err(
            "its envelope's signature is not its certificate's".to_owned()
        ))
    );
}

/// An envelope is read only as an in-toto statement under exactly one signature.
#[test]
fn an_envelope_is_one_signature_over_an_in_toto_statement() {
    let twice = read("/dsseEnvelope/signatures/0/sig").and_then(|sig| {
        edited(
            "/dsseEnvelope/signatures",
            serde_json::json!([{"sig": sig}, {"sig": sig}]),
        )
    });
    assert_eq!(
        twice.map(|bundle| fence(&bundle)),
        Some(Err(
            "its envelope carries other than one signature".to_owned()
        ))
    );
    assert_eq!(
        edited("/dsseEnvelope/payloadType", Value::from("text/plain")).map(|bundle| fence(&bundle)),
        Some(Err(
            "its envelope carries text/plain rather than an in-toto statement".to_owned()
        ))
    );
}

/// A log entry whose time was changed, while still inside the certificate's validity, is
/// one the log did not sign.
#[test]
fn a_log_entry_the_log_did_not_sign_is_refused() {
    let moved = (TAKEN + 60).to_string();
    assert_eq!(
        edited(
            "/verificationMaterial/tlogEntries/0/integratedTime",
            Value::from(moved)
        )
        .map(|bundle| fence(&bundle)),
        Some(Err("the log did not sign the entry it carries".to_owned()))
    );
    assert_eq!(
        edited(
            "/verificationMaterial/tlogEntries/0/inclusionPromise",
            Value::Null
        )
        .map(|bundle| fence(&bundle)),
        Some(Err(
            "its log entry carries no signed entry timestamp".to_owned()
        ))
    );
    assert_eq!(
        edited("/verificationMaterial/tlogEntries", serde_json::json!([]))
            .map(|bundle| fence(&bundle)),
        Some(Err("it carries no entry of the transparency log".to_owned()))
    );
}

/// An entry taken outside the certificate's ten minutes is refused.
#[test]
fn a_certificate_holds_only_while_it_was_valid() {
    for at in [1_796_502_749_i64, 1_796_503_351] {
        assert_eq!(
            edited(
                "/verificationMaterial/tlogEntries/0/integratedTime",
                Value::from(at.to_string())
            )
            .map(|bundle| fence(&bundle)),
            Some(Err(
                "its certificate was not valid when the log took the entry".to_owned()
            ))
        );
    }
}

/// An entry of another kind is refused before anything is read from its body.
#[test]
fn a_log_entry_is_a_dsse_entry() {
    assert_eq!(
        edited(
            "/verificationMaterial/tlogEntries/0/kindVersion/kind",
            Value::from("rekord")
        )
        .map(|bundle| fence(&bundle)),
        Some(Err(
            "its log entry is of kind rekord 0.0.1 rather than dsse 0.0.1".to_owned()
        ))
    );
}

/// A bundle of another media type is refused.
#[test]
fn only_a_sigstore_bundle_is_read() {
    assert_eq!(
        edited("/mediaType", Value::from("application/json")).map(|bundle| fence(&bundle)),
        Some(Err(
            "the attestation is a application/json rather than a Sigstore bundle".to_owned()
        ))
    );
    assert!(
        fence("{}").is_err_and(|why| why.starts_with("the attestation is not a Sigstore bundle"))
    );
}

/// Without the Fulcio authority that issued it, or with that authority's chain cut short,
/// the certificate is no one's.
#[test]
fn a_certificate_holds_only_under_an_authority_the_root_trusts() {
    let refused = Err(
        "its certificate was not issued by a Fulcio authority the trusted root names".to_owned(),
    );
    let without = rooted("/certificateAuthorities", serde_json::json!([]));
    assert_eq!(without.as_ref().map(fence_under), Some(refused.clone()));
    let expired = rooted(
        "/certificateAuthorities/1/validFor",
        serde_json::json!({"start": "2022-04-13T20:06:15Z", "end": "2026-01-01T00:00:00Z"}),
    );
    assert_eq!(expired.as_ref().map(fence_under), Some(refused.clone()));
    let root_only = serde_json::from_str::<Value>(TRUSTED_ROOT)
        .ok()
        .and_then(|root| {
            root.pointer("/certificateAuthorities/1/certChain/certificates/1")
                .cloned()
        })
        .and_then(|last| {
            rooted(
                "/certificateAuthorities/1/certChain/certificates",
                Value::Array(vec![last]),
            )
        });
    assert_eq!(root_only.as_ref().map(fence_under), Some(refused));
}

/// Without the log that took the entry, or before the root trusted it, the entry is no
/// log's.
#[test]
fn a_log_entry_holds_only_in_a_log_the_root_trusted_at_the_time() {
    let refused = Err("its log entry is in no log the trusted root trusted at the time".to_owned());
    let without = rooted("/tlogs", serde_json::json!([]));
    assert_eq!(without.as_ref().map(fence_under), Some(refused.clone()));
    let later = rooted(
        "/tlogs/0/publicKey/validFor/start",
        Value::from("2026-12-06T00:00:00Z"),
    );
    assert_eq!(later.as_ref().map(fence_under), Some(refused));
}

/// The entry the log signed must name this payload, this signature and this certificate.
#[test]
fn a_log_entry_is_bound_to_its_envelope() {
    let body = read("/verificationMaterial/tlogEntries/0/canonicalizedBody");
    let payload = read("/dsseEnvelope/payload").and_then(|payload| BASE64.decode(payload).ok());
    let sig = read("/dsseEnvelope/signatures/0/sig");
    let leaf =
        read("/verificationMaterial/certificate/rawBytes").and_then(|raw| BASE64.decode(raw).ok());
    let cases = body
        .zip(payload)
        .zip(sig)
        .zip(leaf)
        .map(|(((body, payload), sig), leaf)| {
            [
                bound(&body, &payload, &sig, &leaf),
                bound(&body, b"another payload", &sig, &leaf),
                bound(&body, &payload, "c2lnbmF0dXJl", &leaf),
                bound(&body, &payload, &sig, b"another certificate"),
                bound("not base64", &payload, &sig, &leaf),
            ]
        });
    assert_eq!(
        cases,
        Some([
            Ok(()),
            Err("its log entry is for another payload".to_owned()),
            Err("its log entry is for another signature or certificate".to_owned()),
            Err("its log entry is for another signature or certificate".to_owned()),
            Err("its log entry's body is not readable".to_owned()),
        ])
    );
}

/// Either in-toto statement version is read, and nothing else.
#[test]
fn a_payload_is_an_in_toto_statement_about_the_digest() {
    let statement = |kind: &str| {
        format!(r#"{{"_type":"{kind}","subject":[{{"name":"x","digest":{{"sha256":"ab"}}}}]}}"#)
    };
    assert_eq!(
        about(
            statement("https://in-toto.io/Statement/v0.1").as_bytes(),
            "sha256:ab"
        ),
        Ok(())
    );
    assert_eq!(
        about(
            statement("https://in-toto.io/Statement/v1").as_bytes(),
            "sha256:ab"
        ),
        Ok(())
    );
    assert_eq!(
        about(
            statement("https://example.com/Statement").as_bytes(),
            "sha256:ab"
        ),
        Err("its payload is not an in-toto statement".to_owned())
    );
    assert!(about(b"not json", "sha256:ab")
        .is_err_and(|why| why.starts_with("its statement is not readable")));
}

/// A certificate naming its issuer only in the older raw extension is read by it; one
/// with no issuer, or not for signing code, is refused.
#[test]
fn a_certificate_names_its_issuer_and_signs_code() {
    let uri = |text: &str| Ia5String::try_from(text).ok().map(SanType::URI);
    let mail = Ia5String::try_from("release@example.com")
        .ok()
        .map(SanType::Rfc822Name);
    let read = uri(SUBJECT).zip(mail).and_then(|(uri, mail)| {
        let raw = issued(vec![mail.clone()], true, vec![raw_issuer(ISSUER)])?;
        let unnamed = issued(vec![uri.clone()], true, Vec::new())?;
        let unsigning = issued(vec![uri], false, vec![raw_issuer(ISSUER)])?;
        Some([
            named_in(&raw, ISSUER, "release@example.com")?,
            named_in(&unnamed, ISSUER, SUBJECT)?,
            named_in(&unsigning, ISSUER, SUBJECT)?,
        ])
    });
    assert_eq!(
        read,
        Some([
            Ok(()),
            Err("its certificate does not say on whose word it was issued".to_owned()),
            Err("its certificate is not one for signing code".to_owned()),
        ])
    );
}

/// A name of another kind beside the subject is passed over rather than read as one.
#[test]
fn a_certificate_naming_a_host_beside_its_subject_is_read_by_its_subject() {
    let names = Ia5String::try_from(SUBJECT).ok().map(SanType::URI).zip(
        Ia5String::try_from("example.com")
            .ok()
            .map(SanType::DnsName),
    );
    let read = names
        .and_then(|(uri, host)| issued(vec![host, uri], true, vec![raw_issuer(ISSUER)]))
        .and_then(|der| named_in(&der, ISSUER, SUBJECT));
    assert_eq!(read, Some(Ok(())));
}

/// Whether `said` is a refusal starting with `why`.
fn refuses_with(said: Option<&Result<(), String>>, why: &str) -> bool {
    said.is_some_and(|said| said.as_ref().is_err_and(|said| said.starts_with(why)))
}

/// Each part of an attestation or of the trust root that cannot be read refuses, saying
/// which.
#[test]
fn what_cannot_be_read_is_refused_saying_what() {
    let unread = Value::from(BASE64.encode("not der"));
    let bundles = [
        (
            "/verificationMaterial/certificate/rawBytes",
            unread.clone(),
            "its certificate is not readable",
        ),
        (
            "/verificationMaterial/tlogEntries/0/integratedTime",
            Value::from("soon"),
            "its log entry names no time it was taken",
        ),
        (
            "/verificationMaterial/tlogEntries/0/logIndex",
            Value::from("first"),
            "its log entry names no index",
        ),
    ];
    for (pointer, with, why) in bundles {
        let said = edited(pointer, with).map(|bundle| fence(&bundle));
        assert!(refuses_with(said.as_ref(), why), "{why}: {said:?}");
    }
    let fulcio = "its certificate was not issued by a Fulcio authority the trusted root names";
    let chain = "/certificateAuthorities/1/certChain/certificates/0/rawBytes";
    let roots = [
        (chain, Value::from("not base64!"), fulcio),
        (chain, unread.clone(), fulcio),
        (
            "/tlogs/0/publicKey/rawBytes",
            unread,
            "the log's key is not readable",
        ),
    ];
    for (pointer, with, why) in roots {
        let said = rooted(pointer, with).as_ref().map(fence_under);
        assert!(refuses_with(said.as_ref(), why), "{why}: {said:?}");
    }
    assert!(
        root_of("not json").is_err_and(|why| why.starts_with("the trusted root is not readable"))
    );
}

/// A DER `UTF8String` in each length form this reads, and what it refuses.
#[test]
fn a_utf8_string_is_read_in_short_and_long_form() {
    let long = "a".repeat(200);
    let longer = "b".repeat(300);
    let mut one_byte = vec![0x0c, 0x81, 200];
    one_byte.extend_from_slice(long.as_bytes());
    let mut two_bytes = vec![0x0c, 0x82, 0x01, 0x2c];
    two_bytes.extend_from_slice(longer.as_bytes());

    assert_eq!(utf8_string(&[0x0c, 3, b'a', b'b', b'c']), Some("abc"));
    assert_eq!(utf8_string(&one_byte), Some(long.as_str()));
    assert_eq!(utf8_string(&two_bytes), Some(longer.as_str()));
    assert_eq!(utf8_string(&[0x13, 1, b'a']), None);
    assert_eq!(utf8_string(&[0x0c, 2, b'a']), None);
    assert_eq!(utf8_string(&[0x0c, 0x83, 0, 0, 1, b'a']), None);
    assert_eq!(utf8_string(&[0x0c, 1, 0xff]), None);
    assert_eq!(utf8_string(&[]), None);
}

/// A window holds from its start to its end, both included, and forever without an end.
#[test]
fn a_window_holds_between_its_bounds() {
    let window = |start: &str, end: Option<&str>| Window {
        start: start.to_owned(),
        end: end.map(str::to_owned),
    };
    let bounded = window("2026-12-05T20:32:31Z", Some("2026-12-05T20:32:32Z"));
    assert!(!bounded.holds(TAKEN - 1));
    assert!(bounded.holds(TAKEN));
    assert!(bounded.holds(TAKEN + 1));
    assert!(!bounded.holds(TAKEN + 2));
    assert!(window("2021-01-01T00:00:00Z", None).holds(TAKEN));
    assert!(!window("not a time", None).holds(TAKEN));
    assert!(!window("2021-01-01T00:00:00Z", Some("not a time")).holds(TAKEN));
}

/// fence's image, as its manifest pins it.
fn fence_image() -> Image {
    Image::new("ghcr.io/lemonfiber/fence", DIGEST)
}

/// An identity called `named`, of `subject` on GitHub's issuer.
fn identity(named: &str, subject: &str) -> Identity {
    Identity {
        named: named.to_owned(),
        issuer: ISSUER.to_owned(),
        subject: subject.to_owned(),
    }
}

/// The first identity an attestation holds for is the one an answer names, past those it
/// does not.
#[test]
fn an_attestation_that_holds_for_a_named_identity_signs_the_image_as_that_identity() {
    let elsewhere = identity(
        "another workflow",
        "https://github.com/lemonfiber/elsewhere",
    );
    let release = identity("fence's bundle key 1", SUBJECT);

    assert_eq!(
        attested_by(
            &fence_image(),
            &Ok(vec![FENCE.to_owned()]),
            &[elsewhere, release]
        ),
        Provenance::Signed {
            by: "fence's bundle key 1".to_owned()
        }
    );
}

/// An attestation that holds for no identity named refuses, naming each it was tried as.
#[test]
fn an_attestation_no_named_identity_holds_for_is_refused() {
    let read = attested_by(
        &fence_image(),
        &Ok(vec![FENCE.to_owned()]),
        &[identity(
            "another workflow",
            "https://github.com/lemonfiber/elsewhere",
        )],
    );

    assert!(read.refuses(), "{read:?}");
    assert!(
        read.why()
            .contains("attestation 0 as another workflow: its certificate was issued to"),
        "{}",
        read.why()
    );
}

/// No answer, no attestation, and no identity to check one against each establish
/// nothing.
#[test]
fn nothing_that_could_not_be_checked_is_signed_or_refused() {
    let release = [identity("fence's bundle key 1", SUBJECT)];
    let unreachable: Result<Vec<String>, Unanswerable> =
        Err(Unanswerable::about(&fence_image(), "connection refused"));
    let reads = [
        attested_by(&fence_image(), &unreachable, &release),
        attested_by(&fence_image(), &Ok(Vec::new()), &release),
        attested_by(&fence_image(), &Ok(vec![FENCE.to_owned()]), &[]),
    ];

    for read in &reads {
        assert_eq!(read.as_str(), "unproven", "{read:?}");
    }
    let said = [
        "connection refused",
        "offers no attestation",
        "no identity is named",
    ];
    for (read, said) in reads.iter().zip(said) {
        assert!(read.why().contains(said), "{read:?}");
    }
}

/// cosign's own release signature, keyless, with its certificate and its log's promise.
const COSIGN: &str = include_str!("cosign.signature.json");

/// The image cosign's signature is about.
const COSIGN_DIGEST: &str =
    "sha256:b03690aa52bfe94054187142fba24dc54137650682810633901767d8a3e15b31";

/// The identity that made cosign's signature.
fn cosign_identity() -> Identity {
    Identity {
        named: "cosign's release identity".to_owned(),
        issuer: "https://accounts.google.com".to_owned(),
        subject: "keyless@projectsigstore.iam.gserviceaccount.com".to_owned(),
    }
}

/// cosign's signature as a registry offers it, with the field at `pointer` of the fixture
/// replaced by `with`.
fn cosign_with(pointer: &str, with: Value) -> Option<Offered> {
    let mut read: Value = serde_json::from_str(COSIGN).ok()?;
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

/// What `offered` makes of cosign's image against cosign's identity.
fn cosign_read(offered: Option<Offered>) -> Option<Provenance> {
    let image = Image::new("ghcr.io/sigstore/cosign/cosign", COSIGN_DIGEST);
    offered.map(|one| certified_by(&image, &Ok(vec![one]), &[cosign_identity()]))
}

/// The reason `read` gives, where it refuses.
fn refused_for(read: Option<Provenance>) -> Option<String> {
    read.filter(Provenance::refuses)
        .map(|read| read.why().to_owned())
}

/// cosign's keyless signature holds for its image and the identity that made it, read by
/// the e-mail address its certificate names.
#[test]
fn a_keyless_signature_holds_for_its_image_and_the_identity_that_made_it() {
    assert_eq!(
        cosign_read(cosign_with("", Value::Null)),
        Some(Provenance::Signed {
            by: "cosign's release identity".to_owned()
        })
    );
}

/// Each way a keyless signature does not hold refuses it, saying which.
#[test]
fn a_keyless_signature_that_does_not_hold_is_refused_saying_why() {
    let other = r#"{"critical":{"image":{"docker-manifest-digest":"sha256:00"}}}"#;
    let moved = Value::from(1_727_977_674_i64);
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
            &Image::new("ghcr.io/sigstore/cosign/cosign", COSIGN_DIGEST),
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
        let leaf = super::logged::unarmoured(&offered.certified.as_ref()?.certificate)?;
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
