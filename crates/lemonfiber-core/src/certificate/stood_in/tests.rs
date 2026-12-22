use super::super::{der, CERTIFIED};
use super::made;

#[test]
fn the_authority_vouches_for_the_hosts_alone_and_signs_one_certificate_naming_them() {
    let made = made(&["api.radarr.video", "plex.tv"]);
    assert!(made.is_ok(), "{made:?}");
    let Ok(made) = made else {
        return;
    };
    let authority = der(&made.authority, CERTIFIED).unwrap_or_default();
    let (Ok((_, authority)), Ok((_, certificate))) = (
        x509_parser::parse_x509_certificate(&authority),
        x509_parser::parse_x509_certificate(&made.tls.certificate),
    ) else {
        unreachable!("both certificates parse");
    };

    assert!(authority.is_ca());
    let constrained = authority
        .name_constraints()
        .ok()
        .flatten()
        .and_then(|constraints| constraints.value.permitted_subtrees.clone())
        .map(|subtrees| subtrees.len());
    assert_eq!(constrained, Some(2));
    let mut named = super::super::described::dns_names(&certificate);
    named.sort();
    assert_eq!(named, ["api.radarr.video", "plex.tv"]);
    assert_eq!(certificate.issuer(), authority.subject());
    let signed = ring::signature::UnparsedPublicKey::new(
        &ring::signature::ECDSA_P256_SHA256_ASN1,
        &authority.public_key().subject_public_key.data,
    )
    .verify(
        certificate.tbs_certificate.as_ref(),
        &certificate.signature_value.data,
    );
    assert!(signed.is_ok());
    assert!(!format!("{made:?}").contains("PRIVATE"));
}

#[test]
fn a_host_standing_beneath_a_suffix_is_named_as_written_and_the_authority_held_to_the_suffix() {
    let Ok(made) = made(&["*.hash.plex.direct", "plex.tv"]) else {
        unreachable!("the stand-in's certificate is made");
    };
    let authority = der(&made.authority, CERTIFIED).unwrap_or_default();
    let (Ok((_, authority)), Ok((_, certificate))) = (
        x509_parser::parse_x509_certificate(&authority),
        x509_parser::parse_x509_certificate(&made.tls.certificate),
    ) else {
        unreachable!("both certificates parse");
    };
    let mut permitted: Vec<String> = authority
        .name_constraints()
        .ok()
        .flatten()
        .and_then(|constraints| constraints.value.permitted_subtrees.clone())
        .unwrap_or_default()
        .iter()
        .filter_map(|subtree| match subtree.base {
            x509_parser::extensions::GeneralName::DNSName(name) => Some(name.to_owned()),
            _ => None,
        })
        .collect();
    permitted.sort();
    assert_eq!(permitted, ["hash.plex.direct", "plex.tv"]);
    let mut named = super::super::described::dns_names(&certificate);
    named.sort();
    assert_eq!(named, ["*.hash.plex.direct", "plex.tv"]);
}

#[test]
fn the_certificate_names_the_key_of_the_authority_that_signed_it() {
    let Ok(made) = made(&["www.openlibrary.org", "plex.tv"]) else {
        unreachable!("the stand-in's certificate is made");
    };
    let authority = der(&made.authority, CERTIFIED).unwrap_or_default();
    let named = super::super::tests::authority_key_named(&made.tls.certificate);
    let own = super::super::tests::own_key_named(&authority);

    assert!(named.is_some(), "the certificate names no authority key");
    assert_eq!(named, own);
}
