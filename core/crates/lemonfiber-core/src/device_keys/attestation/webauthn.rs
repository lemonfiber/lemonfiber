//! A browser's word, by `WebAuthn`, on the key its authenticator made.
//!
//! Read against the console's own origin and host, the challenge the core issued, the
//! authenticator metadata the operator imported and the models the operator trusts, and
//! nothing else: verifying a registration sends no request anywhere.

use std::time::SystemTime;

use ring::signature::{
    UnparsedPublicKey, VerificationAlgorithm, ECDSA_P256_SHA256_ASN1, RSA_PKCS1_2048_8192_SHA256,
};
use serde::Deserialize;
use x509_parser::prelude::X509Certificate;

use super::cbor::{Cbor, Scalar};
use super::chain;
use super::der::extension;
use crate::device_keys::metadata::{Metadata, Unfit};
use crate::device_keys::{Backing, PublicKey};

/// The client data type a registration is made under.
const CREATED: &str = "webauthn.create";

/// The extension an attestation certificate names its model's AAGUID in.
pub(crate) const AAGUID_EXTENSION: &str = "1.3.6.1.4.1.45724.1.1.4";

/// The organisational unit an attestation certificate of the `packed` format is issued to.
const ATTESTING_UNIT: &str = "Authenticator Attestation";

/// COSE's names for the algorithms an attestation statement is signed with.
mod cose {
    /// ECDSA with SHA-256.
    pub(super) const ES256: i64 = -7;
    /// RSASSA-PKCS1-v1_5 with SHA-256.
    pub(super) const RS256: i64 = -257;
    /// The key type of an elliptic-curve key with two coordinates.
    pub(super) const EC2: i64 = 2;
    /// The curve P-256.
    pub(super) const P256: i64 = 1;
}

/// Where each part of the authenticator data begins, and the flags it carries.
pub(crate) mod at {
    /// The SHA-256 of the relying party id.
    pub(crate) const RP_ID_HASH: usize = 0;
    /// The flags.
    pub(crate) const FLAGS: usize = 32;
    /// The signature counter.
    pub(crate) const COUNTER: usize = 33;
    /// The model's AAGUID.
    pub(crate) const AAGUID: usize = 37;
    /// The length of the credential id.
    pub(crate) const CREDENTIAL_LENGTH: usize = 53;
    /// The credential id.
    pub(crate) const CREDENTIAL: usize = 55;
    /// The user was present.
    pub(crate) const PRESENT: u8 = 0x01;
    /// The user was verified.
    pub(crate) const VERIFIED: u8 = 0x04;
    /// The credential may be backed up to other devices.
    pub(crate) const BACKUP_ELIGIBLE: u8 = 0x08;
    /// Attested credential data follows.
    pub(crate) const ATTESTED: u8 = 0x40;
    /// Extensions follow.
    pub(crate) const EXTENSIONS: u8 = 0x80;
    /// The longest credential id `WebAuthn` allows.
    pub(crate) const LONGEST_CREDENTIAL: usize = 1023;
}

/// What a registration is checked against: the challenge it answers and the console it
/// was made at.
#[derive(Debug, Clone, Copy)]
pub struct Asked<'a> {
    /// The challenge the core issued, in base64url.
    pub challenge: &'a str,
    /// The console, as the core serves it.
    pub console: &'a Console,
}

/// What a browser's registration vouched for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// The key the authenticator made.
    pub key: PublicKey,
    /// The authenticator model's AAGUID, in lower case.
    pub model: String,
    /// The credential id the browser finds the key by, in base64url.
    pub credential: String,
    /// The signature counter it started at.
    pub count: u32,
    /// Where the key lives, as the metadata says of its model.
    pub backing: Backing,
}

/// Why a browser's registration vouches for nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unmade {
    /// It carries no attestation, or one the authenticator made of itself.
    NoAttestation,
    /// Its attestation does not verify, or chains to no root the metadata lists for its
    /// model.
    Unverified,
    /// It is a passkey that may be backed up to other devices.
    Synced,
    /// The authenticator did not verify the user.
    UserNotVerified,
    /// It was made at an origin or for a relying party other than the console's, or in a
    /// frame of another site's page.
    NotTheConsole,
    /// Its key is not an ES256 P-256 key.
    NotEs256,
    /// No authenticator metadata is imported.
    NoMetadata,
    /// The imported metadata does not list its model, by its AAGUID.
    Unlisted(String),
    /// The metadata gives its model no one attachment hint.
    NoAttachment(String),
    /// The metadata gives its model a compromised latest status.
    Compromised(String),
    /// Its model is not on the trusted list, by its AAGUID.
    Untrusted(String),
}

/// The client data a browser signs over, as far as the core reads it.
#[derive(Deserialize)]
pub(crate) struct Client {
    /// What it was made for.
    #[serde(rename = "type")]
    pub(crate) kind: String,
    /// The challenge, in base64url.
    pub(crate) challenge: String,
    /// The origin it was made at.
    pub(crate) origin: String,
    /// Whether it was made in a frame of another site's page.
    #[serde(rename = "crossOrigin", default)]
    pub(crate) cross_origin: bool,
}

/// The console a browser's key is made and used at, as this stack serves it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Console {
    /// Its origin: the scheme, the host and the port.
    pub origin: String,
    /// The host of that origin, the relying party id.
    pub host: String,
}

/// The client data `client` is, where it reads as client data.
pub(crate) fn client(client: &[u8]) -> Option<Client> {
    serde_json::from_slice(client).ok()
}

/// The challenge the client data `client` answers, where it reads as client data.
#[must_use]
pub fn challenge_of(client: &[u8]) -> Option<String> {
    self::client(client).map(|said| said.challenge)
}

/// An attestation object: its format, its statement and the authenticator data.
struct Object {
    /// The statement's format.
    format: String,
    /// What the statement carries.
    statement: Statement,
    /// The authenticator data.
    data: Vec<u8>,
}

/// What a `packed`, `tpm` or `android-key` statement carries.
#[derive(Default)]
struct Statement {
    /// The algorithm it is signed with, in COSE's numbering.
    alg: Option<i64>,
    /// The signature.
    sig: Option<Vec<u8>>,
    /// The attestation certificate and its chain.
    x5c: Option<Vec<Vec<u8>>>,
    /// The version of a TPM's statement.
    ver: Option<String>,
    /// What a TPM signed.
    cert_info: Option<Vec<u8>>,
    /// The public area of the key a TPM certified.
    pub_area: Option<Vec<u8>>,
}

/// The parts of the authenticator data a registration reads.
struct Data {
    /// The SHA-256 of the relying party id.
    rp_id_hash: Vec<u8>,
    /// The flags.
    flags: u8,
    /// The signature counter.
    count: u32,
    /// The model's AAGUID.
    aaguid: [u8; 16],
    /// The credential id.
    credential: Vec<u8>,
    /// The key, where it is an ES256 P-256 one.
    key: Option<PublicKey>,
}

/// What a browser's registration, `object` and `client` as it sent them, vouches for,
/// asked as `asked`, against `metadata` and the models in `trusted` at `now`.
///
/// # Errors
///
/// [`Unmade`] naming why it vouches for nothing.
pub fn made(
    object: &[u8],
    client: &[u8],
    asked: Asked<'_>,
    metadata: Option<&Metadata>,
    trusted: &[String],
    now: SystemTime,
) -> Result<Made, Unmade> {
    let said = self::client(client).ok_or(Unmade::Unverified)?;
    if said.kind != CREATED || said.challenge != asked.challenge {
        return Err(Unmade::Unverified);
    }
    if said.origin != asked.console.origin || said.cross_origin {
        return Err(Unmade::NotTheConsole);
    }
    let object = read(object).ok_or(Unmade::Unverified)?;
    let data = authenticator(&object.data).ok_or(Unmade::Unverified)?;
    let host = ring::digest::digest(&ring::digest::SHA256, asked.console.host.as_bytes());
    if data.rp_id_hash != host.as_ref() {
        return Err(Unmade::NotTheConsole);
    }
    held(data.flags)?;
    let key = data.key.clone().ok_or(Unmade::NotEs256)?;
    let model = written(&data.aaguid);
    if !trusted.iter().any(|one| one.eq_ignore_ascii_case(&model)) {
        return Err(Unmade::Untrusted(model));
    }
    let described = metadata
        .ok_or(Unmade::NoMetadata)?
        .models
        .get(&model)
        .ok_or_else(|| Unmade::Unlisted(model.clone()))?;
    let backing = described.backing().map_err(|why| match why {
        Unfit::NoAttachment => Unmade::NoAttachment(model.clone()),
        Unfit::Compromised => Unmade::Compromised(model.clone()),
    })?;
    let roots: Vec<&[u8]> = described.roots.iter().map(Vec::as_slice).collect();
    let signed = [
        object.data.as_slice(),
        ring::digest::digest(&ring::digest::SHA256, client).as_ref(),
    ]
    .concat();
    attested(&object, &data, &key, &signed, &roots, now)?;
    Ok(Made {
        key,
        model,
        credential: crate::device_keys::encoded(&data.credential),
        count: data.count,
        backing,
    })
}

/// Whether the flags say the user was present and verified and the key stays on its
/// device.
fn held(flags: u8) -> Result<(), Unmade> {
    if flags & at::PRESENT == 0 || flags & at::ATTESTED == 0 {
        return Err(Unmade::Unverified);
    }
    if flags & at::VERIFIED == 0 {
        return Err(Unmade::UserNotVerified);
    }
    if flags & at::BACKUP_ELIGIBLE != 0 {
        return Err(Unmade::Synced);
    }
    Ok(())
}

/// Whether the statement of `object` attests `data` and its key `key`, its signature
/// over `signed`, its certificates read back to one of `roots` at `now`.
fn attested(
    object: &Object,
    data: &Data,
    key: &PublicKey,
    signed: &[u8],
    roots: &[&[u8]],
    now: SystemTime,
) -> Result<(), Unmade> {
    let statement = &object.statement;
    let chain = match (object.format.as_str(), &statement.x5c) {
        ("none", _) | ("packed", None) => return Err(Unmade::NoAttestation),
        ("packed" | "android-key" | "tpm", Some(chain)) => chain,
        _ => return Err(Unmade::Unverified),
    };
    let certificates = chain::read(chain).ok_or(Unmade::Unverified)?;
    let own = certificates.first().ok_or(Unmade::Unverified)?;
    let algorithm = statement
        .alg
        .and_then(algorithm)
        .ok_or(Unmade::Unverified)?;
    let sig = statement.sig.as_deref().ok_or(Unmade::Unverified)?;
    let own_key = own.public_key().subject_public_key.data.as_ref();
    let client = signed.get(object.data.len()..).unwrap_or_default();
    let holds = match object.format.as_str() {
        "packed" => {
            verifies(algorithm, own_key, signed, sig) && packed_certificate(own, &data.aaguid)
        }
        "android-key" => {
            verifies(algorithm, own_key, signed, sig)
                && own.public_key().raw == key.encoded()
                && super::android::for_webauthn(own, client)
        }
        _ => match (&statement.ver, &statement.cert_info, &statement.pub_area) {
            (Some(ver), Some(info), Some(area)) if ver == tpm::VERSION => tpm::attests(
                tpm::Certified { info, area },
                verifies(algorithm, own_key, info, sig),
                own,
                signed,
                key,
                &data.aaguid,
            ),
            _ => false,
        },
    };
    (holds && chain::reaches(&certificates, roots, now))
        .then_some(())
        .ok_or(Unmade::Unverified)
}

/// Whether `sig` is the signature of the key `public` over `message` under `algorithm`.
fn verifies(
    algorithm: &'static dyn VerificationAlgorithm,
    public: &[u8],
    message: &[u8],
    sig: &[u8],
) -> bool {
    UnparsedPublicKey::new(algorithm, public)
        .verify(message, sig)
        .is_ok()
}

/// Whether `own` is a `packed` attestation certificate for the model `aaguid`: issued to
/// the attesting unit, no authority, and naming that model where it names one.
fn packed_certificate(own: &X509Certificate<'_>, aaguid: &[u8; 16]) -> bool {
    let unit = own
        .subject()
        .iter_organizational_unit()
        .any(|unit| unit.as_str().is_ok_and(|unit| unit == ATTESTING_UNIT));
    let no_authority = own
        .basic_constraints()
        .ok()
        .flatten()
        .is_none_or(|held| !held.value.ca);
    let named = extension(own, AAGUID_EXTENSION).is_none_or(|value| names(value, aaguid));
    unit && no_authority && named
}

/// Whether `value`, the AAGUID extension's, names the model `aaguid`.
fn names(value: &[u8], aaguid: &[u8; 16]) -> bool {
    super::der::read_one(value).is_some_and(|octets| {
        super::der::universal(&octets, super::der::tag::OCTETS)
            .is_some_and(|octets| octets.data == aaguid)
    })
}

/// The verification COSE's `alg` names, of those an attestation statement is signed with.
fn algorithm(alg: i64) -> Option<&'static dyn VerificationAlgorithm> {
    match alg {
        cose::ES256 => Some(&ECDSA_P256_SHA256_ASN1),
        cose::RS256 => Some(&RSA_PKCS1_2048_8192_SHA256),
        _ => None,
    }
}

/// An AAGUID as the metadata writes one: lower-case hex, hyphenated 8-4-4-4-12.
fn written(aaguid: &[u8; 16]) -> String {
    let hex = crate::secret::render(aaguid);
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// What the attestation object `bytes` holds: a map of `fmt`, `attStmt` and `authData`,
/// each once and nothing else, and nothing after it.
fn read(bytes: &[u8]) -> Option<Object> {
    let mut cbor = Cbor::over(bytes);
    let mut format = None;
    let mut statement = None;
    let mut data = None;
    for _ in 0..cbor.map()? {
        match cbor.text()?.as_str() {
            "fmt" => once(&mut format, cbor.text()?)?,
            "attStmt" => once(&mut statement, stated(&mut cbor)?)?,
            "authData" => once(&mut data, cbor.bytes()?)?,
            _ => return None,
        }
    }
    cbor.finished().then_some(())?;
    Some(Object {
        format: format?,
        statement: statement?,
        data: data?,
    })
}

/// What a statement carries: a map of `alg`, `sig`, `x5c` and, from a TPM, `ver`,
/// `certInfo` and `pubArea`, each at most once and nothing else.
fn stated(cbor: &mut Cbor<'_>) -> Option<Statement> {
    let mut statement = Statement::default();
    for _ in 0..cbor.map()? {
        match cbor.text()?.as_str() {
            "alg" => once(&mut statement.alg, cbor.integer()?)?,
            "sig" => once(&mut statement.sig, cbor.bytes()?)?,
            "x5c" => {
                let mut certificates = Vec::new();
                for _ in 0..cbor.array()? {
                    certificates.push(cbor.bytes()?);
                }
                once(&mut statement.x5c, certificates)?;
            }
            "ver" => once(&mut statement.ver, cbor.text()?)?,
            "certInfo" => once(&mut statement.cert_info, cbor.bytes()?)?,
            "pubArea" => once(&mut statement.pub_area, cbor.bytes()?)?,
            _ => return None,
        }
    }
    Some(statement)
}

/// The authenticator data `bytes` holds, with the credential it attests: nothing after
/// the key but extensions the flags announce.
fn authenticator(bytes: &[u8]) -> Option<Data> {
    let flags = *bytes.get(at::FLAGS)?;
    let count = u32::from_be_bytes(bytes.get(at::COUNTER..at::AAGUID)?.try_into().ok()?);
    let aaguid: [u8; 16] = bytes
        .get(at::AAGUID..at::CREDENTIAL_LENGTH)?
        .try_into()
        .ok()?;
    let length = bytes.get(at::CREDENTIAL_LENGTH..at::CREDENTIAL)?;
    let length = usize::from(u16::from_be_bytes([*length.first()?, *length.get(1)?]));
    if length > at::LONGEST_CREDENTIAL {
        return None;
    }
    let ends = at::CREDENTIAL.checked_add(length)?;
    let credential = bytes.get(at::CREDENTIAL..ends)?.to_vec();
    let rest = bytes.get(ends..)?;
    let mut cbor = Cbor::over(rest);
    let key = cose_key(&mut cbor).ok()?;
    let finished = cbor.finished() || flags & at::EXTENSIONS != 0;
    finished.then(|| Data {
        rp_id_hash: bytes
            .get(at::RP_ID_HASH..at::FLAGS)
            .unwrap_or_default()
            .to_vec(),
        flags,
        count,
        aaguid,
        credential,
        key,
    })
}

/// Bytes that read as no COSE key at all.
struct NoCoseKey;

/// The key the COSE key read next is, where it is an ES256 P-256 one, and nothing for any
/// other key read whole.
fn cose_key(cbor: &mut Cbor<'_>) -> Result<Option<PublicKey>, NoCoseKey> {
    let mut entries = std::collections::BTreeMap::new();
    for _ in 0..cbor.map().ok_or(NoCoseKey)? {
        let label = cbor.integer().ok_or(NoCoseKey)?;
        let value = cbor.scalar().ok_or(NoCoseKey)?;
        if entries.insert(label, value).is_some() {
            return Err(NoCoseKey);
        }
    }
    let integer = |label: i64| match entries.get(&label) {
        Some(Scalar::Integer(value)) => Some(*value),
        _ => None,
    };
    let coordinate = |label: i64| match entries.get(&label) {
        Some(Scalar::Bytes(value)) if value.len() == 32 => Some(value.as_slice()),
        _ => None,
    };
    let es256 = integer(1) == Some(cose::EC2)
        && integer(3) == Some(cose::ES256)
        && integer(-1) == Some(cose::P256)
        && entries.len() == 5;
    Ok(es256
        .then(|| PublicKey::from_coordinates(coordinate(-2)?, coordinate(-3)?))
        .flatten())
}

/// Fill `slot` with `value`, or nothing where a field came twice.
fn once<T>(slot: &mut Option<T>, value: T) -> Option<()> {
    slot.is_none().then(|| *slot = Some(value))
}

mod tpm;

#[cfg(test)]
mod tests;
