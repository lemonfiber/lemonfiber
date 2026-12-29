//! The TLS every connection this crate makes to a service outside it is wrapped in, and the
//! TLS a stand-in answers the containers it serves over.
//!
//! rustls over aws-lc-rs, trusting the roots bundled into the build, so a static Linux build
//! carries no system TLS library and reads no certificate store of the machine it runs on.

use std::sync::Arc;

use rustls::{ClientConfig, RootCertStore, ServerConfig};
use rustls_pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

/// A client configuration over aws-lc-rs and the bundled roots, or nothing where it could not
/// be built, which with the bundled provider it always can.
pub(crate) fn bundled() -> Option<ClientConfig> {
    let roots: RootCertStore = webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect();
    Some(
        ClientConfig::builder_with_provider(
            Arc::new(rustls::crypto::aws_lc_rs::default_provider()),
        )
        .with_safe_default_protocol_versions()
        .ok()?
        .with_root_certificates(roots)
        .with_no_client_auth(),
    )
}

/// A server configuration over aws-lc-rs answering with the DER `certificate` and its PKCS #8
/// `key`; why not, where rustls will not serve them.
pub(crate) fn serving(certificate: Vec<u8>, key: Vec<u8>) -> Result<ServerConfig, String> {
    ServerConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .and_then(|builder| {
            builder.with_no_client_auth().with_single_cert(
                vec![CertificateDer::from(certificate)],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
            )
        })
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests;
