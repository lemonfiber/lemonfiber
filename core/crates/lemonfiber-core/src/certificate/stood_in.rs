//! The certificate authority a recording's TLS stand-ins answer under, and the one
//! certificate it signs, naming each host stood in for over TLS and the authority's key.
//!
//! The authority is made for one run alone. It may vouch for nothing but those hosts, and
//! its key is never written down, so nothing is signed by it again. The stand-ins are
//! handed the certificate and its key; each service reaching one is handed the authority's
//! certificate alone to trust.

use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, GeneralSubtree, IsCa,
    Issuer, KeyPair, KeyUsagePurpose, NameConstraints,
};

use lemonfiber_manifest::container::egressed::wildcard_suffix;

use super::{pem, Unkept, CERTIFIED};
use crate::ports::serving::Tls;

/// The key the authority and the certificate are each made with.
const MADE_WITH: &rcgen::SignatureAlgorithm = &rcgen::PKCS_ECDSA_P256_SHA256;

/// What the authority is called in its certificate.
const AUTHORITY_NAME: &str = "lemonfiber plugin record, for one run's stand-ins alone";

/// An authority's certificate, as PEM, and the certificate it signed with that
/// certificate's key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StoodIn {
    /// The authority's certificate.
    pub(crate) authority: String,
    /// The certificate it signed, and its key.
    pub(crate) tls: Tls,
}

/// A new authority vouching for `hosts` alone, a host written `*.<suffix>` for the names
/// beneath that suffix, and the certificate it signs naming them as written.
///
/// # Errors
///
/// [`Unkept::Unmade`] where either cannot be made.
pub(crate) fn made(hosts: &[&str]) -> Result<StoodIn, Unkept> {
    let named: Vec<String> = hosts.iter().map(|host| (*host).to_owned()).collect();
    let mut authority = CertificateParams::new(Vec::<String>::new())?;
    authority.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    authority
        .distinguished_name
        .push(DnType::CommonName, AUTHORITY_NAME);
    authority.key_usages = vec![KeyUsagePurpose::KeyCertSign];
    authority.name_constraints = Some(NameConstraints {
        permitted_subtrees: hosts
            .iter()
            .map(|host| wildcard_suffix(host).unwrap_or(host).to_owned())
            .map(GeneralSubtree::DnsName)
            .collect(),
        excluded_subtrees: Vec::new(),
    });
    let signing = KeyPair::generate_for(MADE_WITH)?;
    let signed_authority = authority.self_signed(&signing)?;
    let issuer = Issuer::new(authority, signing);
    let mut leaf = CertificateParams::new(named)?;
    leaf.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    leaf.use_authority_key_identifier_extension = true;
    let key = KeyPair::generate_for(MADE_WITH)?;
    let certificate = leaf.signed_by(&key, &issuer)?;
    Ok(StoodIn {
        authority: pem(CERTIFIED, signed_authority.der()),
        tls: Tls {
            certificate: certificate.der().to_vec(),
            key: key.serialize_der(),
        },
    })
}

#[cfg(test)]
mod tests;
