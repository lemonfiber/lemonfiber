//! The FIDO Metadata Service's file as a test signs one, under a root of the test's own.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine as _;
use rcgen::{
    date_time_ymd, BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair,
    KeyUsagePurpose,
};
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};
use serde_json::{json, Value};

/// The moment every certificate made here holds at, in seconds since the epoch.
pub const SIGNED_AT: u64 = 1_798_761_600;

/// The moment every certificate made here holds at.
#[must_use]
pub fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(SIGNED_AT)
}

/// An authority's parameters, under `name`.
fn authority(name: &str) -> Option<CertificateParams> {
    let mut params = CertificateParams::new(Vec::<String>::new()).ok()?;
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    params.distinguished_name.push(DnType::CommonName, name);
    params.not_before = date_time_ymd(2020, 1, 1);
    params.not_after = date_time_ymd(2040, 1, 1);
    Some(params)
}

/// A root, an authority below it and a signing certificate made out to `signer` until
/// `until`: the root's DER, the chain from the signing certificate up, and its key's
/// PKCS #8 document.
pub struct Service {
    /// The root's DER.
    pub root: Vec<u8>,
    /// The chain, the signing certificate first, each as DER.
    pub chain: Vec<Vec<u8>>,
    /// The signing key, as PKCS #8.
    pub key: Vec<u8>,
}

impl Service {
    /// A service signing as `signer` until the start of the year `until`.
    #[must_use]
    pub fn signing_as(signer: &str, until: i32) -> Option<Self> {
        let root_key = KeyPair::generate().ok()?;
        let root_params = authority("Test Root R46")?;
        let root = root_params.self_signed(&root_key).ok()?.der().to_vec();
        let middle_key = KeyPair::generate().ok()?;
        let middle = authority("Test TLS CA")?
            .signed_by(&middle_key, &Issuer::new(root_params, root_key))
            .ok()?
            .der()
            .to_vec();
        let key =
            EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new())
                .ok()?
                .as_ref()
                .to_vec();
        let mut leaf = CertificateParams::new(vec![signer.to_owned()]).ok()?;
        leaf.distinguished_name.push(DnType::CommonName, signer);
        leaf.not_before = date_time_ymd(2020, 1, 1);
        leaf.not_after = date_time_ymd(until, 1, 1);
        let middle_params = authority("Test TLS CA")?;
        let issued = leaf
            .signed_by(
                &KeyPair::try_from(key.as_slice()).ok()?,
                &Issuer::new(middle_params, middle_key),
            )
            .ok()?
            .der()
            .to_vec();
        Some(Self {
            root,
            chain: vec![issued, middle],
            key,
        })
    }

    /// `payload` signed as the service signs its file, under `alg`.
    #[must_use]
    pub fn signed(&self, payload: &Value, alg: &str) -> String {
        let header = json!({
            "alg": alg,
            "typ": "JWT",
            "x5c": self.chain.iter().map(|der| STANDARD.encode(der)).collect::<Vec<_>>(),
        });
        let header = URL_SAFE_NO_PAD.encode(header.to_string());
        let payload = URL_SAFE_NO_PAD.encode(payload.to_string());
        let input = format!("{header}.{payload}");
        let signature = EcdsaKeyPair::from_pkcs8(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            &self.key,
            &SystemRandom::new(),
        )
        .ok()
        .and_then(|pair| pair.sign(&SystemRandom::new(), input.as_bytes()).ok())
        .map(|signature| URL_SAFE_NO_PAD.encode(signature.as_ref()))
        .unwrap_or_default();
        format!("{input}.{signature}")
    }
}

/// An entry for a model, attached as `hints` say, its latest status `status`.
#[must_use]
pub fn entry(aaguid: &str, hints: &[&str], status: &str) -> Value {
    json!({
        "aaguid": aaguid,
        "metadataStatement": {
            "legalHeader": "Retrieval and use of this file indicates acceptance.",
            "aaguid": aaguid,
            "attestationRootCertificates": [STANDARD.encode(b"a root")],
            "attachmentHint": hints,
        },
        "statusReports": [{"status": status, "effectiveDate": "2026-01-01"}],
    })
}

/// The payload of a file numbered `no`, listing `entries`.
#[must_use]
pub fn payload(no: u64, entries: &[Value]) -> Value {
    json!({
        "legalHeader": "Retrieval and use of this file indicates acceptance.",
        "no": no,
        "nextUpdate": "2027-01-01",
        "entries": entries,
    })
}
