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
