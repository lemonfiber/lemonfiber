//! A TPM's attestation of a browser's key: the TPM certifies the key's public area with
//! its attestation identity key, whose certificate chains to the model's roots.
//!
//! Read as the TPM 2.0 structures are written, big-endian, each length given up front,
//! and nothing after the last field.

use ring::digest::{Algorithm, SHA256, SHA384};
use x509_parser::prelude::X509Certificate;
use x509_parser::x509::X509Version;

use super::super::der::extension;
use super::AAGUID_EXTENSION;
use crate::device_keys::PublicKey;

/// What every attestation a TPM makes begins with.
const GENERATED: u32 = 0xff54_4347;

/// The kind of attestation that certifies a key.
const CERTIFY: u16 = 0x8017;

/// The algorithm of an elliptic-curve key.
const ECC: u16 = 0x0023;

/// The curve P-256.
const P256: u16 = 0x0003;

/// The algorithm standing for none.
const NULL: u16 = 0x0010;

/// The version of the statement a browser sends.
pub(super) const VERSION: &str = "2.0";

/// The extended key usage an attestation identity key's certificate carries.
const AIK_USAGE: &str = "2.23.133.8.3";

/// Bytes in each coordinate of a P-256 point.
const COORDINATE: usize = 32;

/// Bytes in the clock an attestation carries: the clock, the counts of resets and of
/// restarts, and whether it is safe.
const CLOCK: usize = 17;

/// Bytes in the firmware version an attestation carries.
const FIRMWARE: usize = 8;

/// A reader over one TPM structure.
struct Reader<'a> {
    /// What is left to read.
    left: &'a [u8],
}

impl<'a> Reader<'a> {
    /// The next `length` bytes.
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, left) = self.left.split_at_checked(length)?;
        self.left = left;
        Some(taken)
    }

    /// The next two bytes, as a number.
    fn u16(&mut self) -> Option<u16> {
        self.take(2)?.try_into().ok().map(u16::from_be_bytes)
    }

    /// The next four bytes, as a number.
    fn u32(&mut self) -> Option<u32> {
        self.take(4)?.try_into().ok().map(u32::from_be_bytes)
    }

    /// The next sized buffer: two bytes of length, then that many.
    fn sized(&mut self) -> Option<&'a [u8]> {
        let length = usize::from(self.u16()?);
        self.take(length)
    }
}

/// The digest a TPM names `algorithm` by, of those a key's name is made with.
fn digest(algorithm: u16) -> Option<&'static Algorithm> {
    match algorithm {
        0x000b => Some(&SHA256),
        0x000c => Some(&SHA384),
        _ => None,
    }
}

/// Whether `area`, a TPM's public area, is the P-256 key `key`, and its name as the TPM
/// writes one: the name algorithm, then that algorithm's digest of the area.
fn named(area: &[u8], key: &PublicKey) -> Option<Vec<u8>> {
    let mut read = Reader { left: area };
    let kind = read.u16()?;
    let name_algorithm = read.u16()?;
    read.u32()?;
    read.sized()?;
    let symmetric = read.u16()?;
    let scheme = read.u16()?;
    if scheme != NULL {
        read.u16()?;
    }
    let curve = read.u16()?;
    let kdf = read.u16()?;
    if kdf != NULL {
        read.u16()?;
    }
    let x = read.sized()?;
    let y = read.sized()?;
    let point = key.point();
    let same = kind == ECC
        && symmetric == NULL
        && curve == P256
        && read.left.is_empty()
        && x.len() == COORDINATE
        && y.len() == COORDINATE
        && point.get(1..=COORDINATE) == Some(x)
        && point.get(COORDINATE + 1..) == Some(y);
    let hashed = ring::digest::digest(digest(name_algorithm)?, area);
    same.then(|| [name_algorithm.to_be_bytes().as_slice(), hashed.as_ref()].concat())
}

/// Whether `info`, what the TPM signed, certifies the key named `name` for the
/// registration whose signed bytes digest to `signed` under `algorithm`.
fn certifies(info: &[u8], name: &[u8], signed: &[u8], algorithm: &'static Algorithm) -> bool {
    attested(info).is_some_and(|(magic, kind, extra, certified)| {
        magic == GENERATED
            && kind == CERTIFY
            && extra == ring::digest::digest(algorithm, signed).as_ref()
            && certified == name
    })
}

/// What `info` holds, where it holds a whole attestation: its magic number, its kind, the
/// extra data it was made over, and the name of what it attests.
fn attested(info: &[u8]) -> Option<(u32, u16, &[u8], &[u8])> {
    let mut read = Reader { left: info };
    let magic = read.u32()?;
    let kind = read.u16()?;
    read.sized()?;
    let extra = read.sized()?;
    read.take(CLOCK)?;
    read.take(FIRMWARE)?;
    let certified = read.sized()?;
    read.sized()?;
    read.left
        .is_empty()
        .then_some((magic, kind, extra, certified))
}

/// Whether `own` is an attestation identity key's certificate for the model `aaguid`:
/// version 3, its subject empty, naming the TPM by an alternative name, for identity
/// keys alone, no authority, and naming that model where it names one.
fn identity_key(own: &X509Certificate<'_>, aaguid: &[u8; 16]) -> bool {
    let usage = own
        .extended_key_usage()
        .ok()
        .flatten()
        .is_some_and(|usage| {
            usage
                .value
                .other
                .iter()
                .any(|oid| oid.to_id_string() == AIK_USAGE)
        });
    let no_authority = own
        .basic_constraints()
        .ok()
        .flatten()
        .is_none_or(|held| !held.value.ca);
    let alternative = own.subject_alternative_name().ok().flatten().is_some();
    let named = extension(own, AAGUID_EXTENSION).is_none_or(|value| super::names(value, aaguid));
    own.version() == X509Version::V3
        && own.subject().iter().next().is_none()
        && alternative
        && usage
        && no_authority
        && named
}

/// What a TPM's statement carries beyond the signature and the chain.
#[derive(Debug, Clone, Copy)]
pub(super) struct Certified<'a> {
    /// What the TPM signed.
    pub(super) info: &'a [u8],
    /// The public area of the key it certified.
    pub(super) area: &'a [u8],
}

/// Whether `certified`, its signature over what the TPM signed verified by `verifies`,
/// attests `key` for the registration whose signed bytes are `signed`, by the identity
/// key `own` for the model `aaguid`.
pub(super) fn attests(
    certified: Certified<'_>,
    verifies: bool,
    own: &X509Certificate<'_>,
    signed: &[u8],
    key: &PublicKey,
    aaguid: &[u8; 16],
) -> bool {
    named(certified.area, key).is_some_and(|name| {
        verifies && certifies(certified.info, &name, signed, &SHA256) && identity_key(own, aaguid)
    })
}

#[cfg(test)]
mod tests;
