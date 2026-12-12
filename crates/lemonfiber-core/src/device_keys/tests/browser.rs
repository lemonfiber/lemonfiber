//! A browser's registration as a test writes one, each part a test can change.

use std::collections::BTreeMap;

use rcgen::{CustomExtension, KeyPair};
use serde_json::json;

use super::testing::{arcs, cbor, now, pair, point, sequence, signed, tlv, Authority};
use crate::device_keys::attestation::webauthn::{made, Asked, Console, Made, Unmade};
use crate::device_keys::metadata::{Metadata, Model};

pub(crate) const ORIGIN: &str = "https://house.example:8443";
pub(crate) const HOST: &str = "house.example";
pub(crate) const CHALLENGE: &str = "c2lnbi10aGlzLWNoYWxsZW5nZQ";
pub(crate) const MODEL: &str = "ee882879-721c-4913-9775-3dfcce97072a";
pub(crate) const AAGUID: [u8; 16] = [
    0xee, 0x88, 0x28, 0x79, 0x72, 0x1c, 0x49, 0x13, 0x97, 0x75, 0x3d, 0xfc, 0xce, 0x97, 0x07, 0x2a,
];
pub(crate) const CREDENTIAL: &[u8] = b"a-credential-id";

pub(crate) fn console() -> Console {
    Console {
        origin: ORIGIN.to_owned(),
        host: HOST.to_owned(),
    }
}

/// Which statement a registration carries.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Packed,
    Android,
    Tpm,
}

/// One registration as a browser sends it, with each part a test can change.
pub(crate) struct Registration {
    pub(crate) kind_of: Format,
    pub(crate) version: &'static str,
    pub(crate) description: Option<Vec<u8>>,
    pub(crate) info: Option<Vec<u8>>,
    pub(crate) root: Authority,
    pub(crate) attesting: KeyPair,
    pub(crate) credential: KeyPair,
    pub(crate) kind: &'static str,
    pub(crate) challenge: String,
    pub(crate) origin: &'static str,
    pub(crate) framed: bool,
    pub(crate) host: &'static str,
    pub(crate) flags: u8,
    pub(crate) format: &'static str,
    pub(crate) x5c: bool,
    pub(crate) aaguid_extension: Option<[u8; 16]>,
    pub(crate) key: Option<Vec<u8>>,
    pub(crate) after_the_key: Vec<u8>,
    pub(crate) alg: i64,
}

impl Registration {
    pub(crate) fn new() -> Self {
        Self {
            kind_of: Format::Packed,
            version: "2.0",
            description: None,
            info: None,
            root: Authority::root("Test Attestation Root"),
            attesting: pair(),
            credential: pair(),
            kind: "webauthn.create",
            challenge: CHALLENGE.to_owned(),
            origin: ORIGIN,
            framed: false,
            host: HOST,
            flags: 0x45,
            format: "packed",
            x5c: true,
            aaguid_extension: Some(AAGUID),
            key: None,
            after_the_key: Vec::new(),
            alg: -7,
        }
    }

    pub(crate) fn cose_key(&self) -> Vec<u8> {
        let (x, y) = point(&self.credential);
        [
            cbor::map(5),
            cbor::integer(1),
            cbor::integer(2),
            cbor::integer(3),
            cbor::integer(-7),
            cbor::integer(-1),
            cbor::integer(1),
            cbor::integer(-2),
            cbor::bytes(&x),
            cbor::integer(-3),
            cbor::bytes(&y),
        ]
        .concat()
    }

    pub(crate) fn data(&self) -> Vec<u8> {
        let length = u16::try_from(CREDENTIAL.len()).unwrap_or_default();
        [
            ring::digest::digest(&ring::digest::SHA256, self.host.as_bytes())
                .as_ref()
                .to_vec(),
            vec![self.flags],
            7_u32.to_be_bytes().to_vec(),
            AAGUID.to_vec(),
            length.to_be_bytes().to_vec(),
            CREDENTIAL.to_vec(),
            self.key.clone().unwrap_or_else(|| self.cose_key()),
            self.after_the_key.clone(),
        ]
        .concat()
    }

    pub(crate) fn client(&self) -> Vec<u8> {
        json!({
            "type": self.kind,
            "challenge": self.challenge,
            "origin": self.origin,
            "crossOrigin": self.framed,
        })
        .to_string()
        .into_bytes()
    }

    pub(crate) fn certificate(&self) -> Vec<u8> {
        let extensions = self
            .aaguid_extension
            .map(|aaguid| {
                CustomExtension::from_oid_content(
                    &arcs(crate::device_keys::attestation::webauthn::AAGUID_EXTENSION),
                    tlv(&[0x04], &aaguid),
                )
            })
            .into_iter()
            .collect();
        self.root.certify_attesting(&self.attesting, extensions)
    }

    pub(crate) fn object(&self) -> Vec<u8> {
        let data = self.data();
        let message = [
            data.as_slice(),
            ring::digest::digest(&ring::digest::SHA256, &self.client()).as_ref(),
        ]
        .concat();
        let statement = match self.kind_of {
            Format::Packed => self.packed(&message),
            Format::Android => self.android(&message),
            Format::Tpm => self.tpm(&message),
        };
        let format = match self.kind_of {
            Format::Packed => self.format,
            Format::Android => "android-key",
            Format::Tpm => "tpm",
        };
        [
            cbor::map(3),
            cbor::text("fmt"),
            cbor::text(format),
            cbor::text("attStmt"),
            cbor::map(statement.len() / 2),
            statement.concat(),
            cbor::text("authData"),
            cbor::bytes(&data),
        ]
        .concat()
    }

    pub(crate) fn android(&self, message: &[u8]) -> Vec<Vec<u8>> {
        let (_, client) = message.split_at(message.len().saturating_sub(32));
        let description = self
            .description
            .clone()
            .unwrap_or_else(|| described(client, false));
        let extension =
            CustomExtension::from_oid_content(&arcs("1.3.6.1.4.1.11129.2.1.17"), description);
        let own = self
            .root
            .certify("Android Keystore Key", &self.credential, vec![extension]);
        vec![
            cbor::text("alg"),
            cbor::integer(self.alg),
            cbor::text("sig"),
            cbor::bytes(&signed(&self.credential, message)),
            cbor::text("x5c"),
            cbor::array(1),
            cbor::bytes(&own),
        ]
    }

    pub(crate) fn area(&self) -> Vec<u8> {
        let (x, y) = point(&self.credential);
        [
            &[0x00, 0x23, 0x00, 0x0b, 0x00, 0x05, 0x04, 0x72, 0x00, 0x00][..],
            &[0x00, 0x10, 0x00, 0x10, 0x00, 0x03, 0x00, 0x10, 0x00, 0x20],
            x.as_slice(),
            &[0x00, 0x20],
            y.as_slice(),
        ]
        .concat()
    }

    pub(crate) fn tpm(&self, message: &[u8]) -> Vec<Vec<u8>> {
        let area = self.area();
        let info = self
            .info
            .clone()
            .unwrap_or_else(|| certified(&area, message));
        let own = self.root.certify_identity(&self.attesting, Vec::new());
        vec![
            cbor::text("ver"),
            cbor::text(self.version),
            cbor::text("alg"),
            cbor::integer(self.alg),
            cbor::text("sig"),
            cbor::bytes(&signed(&self.attesting, &info)),
            cbor::text("x5c"),
            cbor::array(1),
            cbor::bytes(&own),
            cbor::text("certInfo"),
            cbor::bytes(&info),
            cbor::text("pubArea"),
            cbor::bytes(&area),
        ]
    }

    pub(crate) fn packed(&self, message: &[u8]) -> Vec<Vec<u8>> {
        let message = message.to_vec();
        let mut statement = vec![
            cbor::text("alg"),
            cbor::integer(self.alg),
            cbor::text("sig"),
            cbor::bytes(&signed(&self.attesting, &message)),
        ];
        if self.x5c {
            statement.extend([
                cbor::text("x5c"),
                cbor::array(1),
                cbor::bytes(&self.certificate()),
            ]);
        }
        statement
    }

    pub(crate) fn metadata(&self, attachment: &[&str], status: Option<&str>) -> Metadata {
        let model = Model {
            roots: vec![self.root.der.clone()],
            attachment: attachment.iter().map(|hint| (*hint).to_owned()).collect(),
            status: status.map(str::to_owned),
        };
        Metadata {
            serial: 1,
            next_update: crate::instant::Instant::EPOCH,
            models: BTreeMap::from([(MODEL.to_owned(), model)]),
        }
    }

    pub(crate) fn made_under(
        &self,
        metadata: Option<&Metadata>,
        trusted: &[&str],
    ) -> Result<Made, Unmade> {
        let trusted: Vec<String> = trusted.iter().map(|one| (*one).to_owned()).collect();
        made(
            &self.object(),
            &self.client(),
            Asked {
                challenge: CHALLENGE,
                console: &console(),
            },
            metadata,
            &trusted,
            now(),
        )
    }

    pub(crate) fn made(&self) -> Result<Made, Unmade> {
        self.made_under(Some(&self.metadata(&["external"], None)), &[MODEL])
    }
}

/// A key description written for a registration whose client data hashes to `client`,
/// bound to every app where `every_app`.
pub(crate) fn described(client: &[u8], every_app: bool) -> Vec<u8> {
    let software: Vec<Vec<u8>> = every_app
        .then(|| tlv(&[0xbf, 0x84, 0x58], &tlv(&[0x05], &[])))
        .into_iter()
        .collect();
    sequence(&[
        tlv(&[0x02], &[4]),
        tlv(&[0x0a], &[1]),
        tlv(&[0x02], &[4]),
        tlv(&[0x0a], &[1]),
        tlv(&[0x04], client),
        tlv(&[0x04], b""),
        sequence(&software),
        sequence(&[
            tlv(&[0xa1], &tlv(&[0x31], &tlv(&[0x02], &[2]))),
            tlv(&[0xbf, 0x85, 0x3e], &tlv(&[0x02], &[0])),
        ]),
    ])
}

/// What a TPM signs certifying the key whose public area is `area`, for the registration
/// whose signed bytes are `message`.
pub(crate) fn certified(area: &[u8], message: &[u8]) -> Vec<u8> {
    let sized = |bytes: &[u8]| {
        [
            u16::try_from(bytes.len())
                .unwrap_or_default()
                .to_be_bytes()
                .as_slice(),
            bytes,
        ]
        .concat()
    };
    let name = [
        &[0x00, 0x0b][..],
        ring::digest::digest(&ring::digest::SHA256, area).as_ref(),
    ]
    .concat();
    [
        0xff54_4347_u32.to_be_bytes().to_vec(),
        0x8017_u16.to_be_bytes().to_vec(),
        sized(b"signer"),
        sized(ring::digest::digest(&ring::digest::SHA256, message).as_ref()),
        vec![0; 17],
        vec![0; 8],
        sized(&name),
        sized(&name),
    ]
    .concat()
}
