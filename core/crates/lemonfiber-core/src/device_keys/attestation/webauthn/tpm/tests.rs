use rcgen::{
    BasicConstraints, CertificateParams, CustomExtension, ExtendedKeyUsagePurpose, IsCa, KeyPair,
};
use x509_parser::prelude::{FromDer as _, X509Certificate};

use super::{attested, certifies, identity_key, named, Certified, Reader};
use crate::device_keys::testing::{arcs, pair, point, public, tlv, Authority};

const AAGUID: [u8; 16] = [7; 16];

fn sized(bytes: &[u8]) -> Vec<u8> {
    [
        u16::try_from(bytes.len())
            .unwrap_or_default()
            .to_be_bytes()
            .as_slice(),
        bytes,
    ]
    .concat()
}

/// A public area for `pair`'s key, of type `kind` on `curve`, with `scheme` and `kdf`.
fn area(pair: &KeyPair, kind: u16, curve: u16, scheme: &[u8], kdf: &[u8]) -> Vec<u8> {
    let (x, y) = point(pair);
    [
        kind.to_be_bytes().to_vec(),
        vec![0x00, 0x0b, 0, 0, 0, 0],
        sized(b""),
        vec![0x00, 0x10],
        scheme.to_vec(),
        curve.to_be_bytes().to_vec(),
        kdf.to_vec(),
        sized(&x),
        sized(&y),
    ]
    .concat()
}

fn info(magic: u32, kind: u16, extra: &[u8], name: &[u8]) -> Vec<u8> {
    [
        magic.to_be_bytes().to_vec(),
        kind.to_be_bytes().to_vec(),
        sized(b"signer"),
        sized(extra),
        vec![0; 17],
        vec![0; 8],
        sized(name),
        sized(name),
    ]
    .concat()
}

#[test]
fn a_public_area_is_named_where_it_is_the_p256_key_given() {
    let pair = pair();
    let key = public(&pair);
    let plain = area(&pair, 0x0023, 0x0003, &[0x00, 0x10], &[0x00, 0x10]);
    let name = named(&plain, &key);
    let digest = ring::digest::digest(&ring::digest::SHA256, &plain);
    assert_eq!(name, Some([&[0x00, 0x0b][..], digest.as_ref()].concat()));
    let schemed = area(
        &pair,
        0x0023,
        0x0003,
        &[0x00, 0x18, 0x00, 0x0b],
        &[0x00, 0x20, 0x00, 0x0b],
    );
    assert!(named(&schemed, &key).is_some());
    let other = public(&crate::device_keys::testing::pair());
    for wrong in [
        area(&pair, 0x0001, 0x0003, &[0x00, 0x10], &[0x00, 0x10]),
        area(&pair, 0x0023, 0x0004, &[0x00, 0x10], &[0x00, 0x10]),
        [plain.clone(), vec![0]].concat(),
        plain
            .split_last()
            .map(|(_, rest)| rest.to_vec())
            .unwrap_or_default(),
    ] {
        assert_eq!(named(&wrong, &key), None);
    }
    assert_eq!(named(&plain, &other), None);
    let mut sha1 = plain.clone();
    if let Some(hash) = sha1.get_mut(3) {
        *hash = 0x04;
    }
    assert_eq!(named(&sha1, &key), None);
    let mut sha384 = plain;
    if let Some(hash) = sha384.get_mut(3) {
        *hash = 0x0c;
    }
    assert!(named(&sha384, &key).is_some());
}

#[test]
fn what_the_tpm_signed_certifies_only_the_name_and_the_registration_it_was_made_for() {
    let extra = ring::digest::digest(&ring::digest::SHA256, b"signed");
    let good = info(0xff54_4347, 0x8017, extra.as_ref(), b"name");
    let sha = &ring::digest::SHA256;
    assert!(certifies(&good, b"name", b"signed", sha));
    assert!(!certifies(&good, b"other", b"signed", sha));
    assert!(!certifies(&good, b"name", b"other", sha));
    assert!(!certifies(
        &info(0, 0x8017, extra.as_ref(), b"name"),
        b"name",
        b"signed",
        sha
    ));
    assert!(!certifies(
        &info(0xff54_4347, 0x8014, extra.as_ref(), b"name"),
        b"name",
        b"signed",
        sha
    ));
    assert!(!certifies(
        &[good.clone(), vec![0]].concat(),
        b"name",
        b"signed",
        sha
    ));
    let short = good.split_last().map(|(_, rest)| rest).unwrap_or_default();
    assert_eq!(attested(short), None);
    let mut read = Reader { left: &[1] };
    assert_eq!(read.u16(), None);
    assert_eq!(read.u32(), None);
}

/// An identity key certificate as `params` writes it, signed by its own key.
fn certificate(params: &CertificateParams, key: &KeyPair) -> Vec<u8> {
    params
        .self_signed(key)
        .map(|made| made.der().to_vec())
        .unwrap_or_default()
}

#[test]
fn an_identity_key_certificate_has_no_subject_an_alternative_name_and_the_identity_usage() {
    let root = Authority::root("Test Root");
    let key = pair();
    let named_model =
        CustomExtension::from_oid_content(&arcs("1.3.6.1.4.1.45724.1.1.4"), tlv(&[0x04], &AAGUID));
    let good = root.certify_identity(&key, vec![named_model.clone()]);
    let read = |der: &[u8]| {
        X509Certificate::from_der(der)
            .is_ok_and(|(_, certificate)| identity_key(&certificate, &AAGUID))
    };
    assert!(read(&good));
    let other_model =
        CustomExtension::from_oid_content(&arcs("1.3.6.1.4.1.45724.1.1.4"), tlv(&[0x04], &[8; 16]));
    assert!(!read(&root.certify_identity(&key, vec![other_model])));
    assert!(!read(&root.certify("Named", &key, Vec::new())));
    let identity = || {
        let mut params = CertificateParams::new(vec!["tpm.example".to_owned()])
            .unwrap_or_else(|_| unreachable!());
        params.distinguished_name = rcgen::DistinguishedName::new();
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::Other(arcs("2.23.133.8.3"))];
        params
    };
    let mut authority = identity();
    authority.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    assert!(!read(&certificate(&authority, &key)));
    let mut unnamed = identity();
    unnamed.subject_alt_names = Vec::new();
    assert!(!read(&certificate(&unnamed, &key)));
    let mut unused = identity();
    unused.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    assert!(!read(&certificate(&unused, &key)));
    assert!(read(&certificate(&identity(), &key)));
}

#[test]
fn a_statement_attests_only_where_every_part_holds() {
    let root = Authority::root("Test Root");
    let pair = pair();
    let key = public(&pair);
    let area = area(&pair, 0x0023, 0x0003, &[0x00, 0x10], &[0x00, 0x10]);
    let name = named(&area, &key).unwrap_or_default();
    let extra = ring::digest::digest(&ring::digest::SHA256, b"signed");
    let info = info(0xff54_4347, 0x8017, extra.as_ref(), &name);
    let own = root.certify_identity(&pair, Vec::new());
    let Ok((_, own)) = X509Certificate::from_der(&own) else {
        unreachable!("the certificate reads")
    };
    let certified = Certified {
        info: &info,
        area: &area,
    };
    assert!(super::attests(
        certified, true, &own, b"signed", &key, &AAGUID
    ));
    assert!(!super::attests(
        certified, false, &own, b"signed", &key, &AAGUID
    ));
    let unread = Certified {
        info: &info,
        area: b"",
    };
    assert!(!super::attests(
        unread, true, &own, b"signed", &key, &AAGUID
    ));
}
