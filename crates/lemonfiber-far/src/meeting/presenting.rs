//! The certificate the stack's end presents, to the far end and to the line.

use std::sync::Arc;

use lemonfiber_pin::sha256;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio_rustls::TlsAcceptor;

/// The certificate the stack's end presents, and how a connection to it is encrypted.
#[derive(Clone)]
pub struct Presenting {
    pub(crate) encrypting: TlsAcceptor,
    /// Its SHA-256.
    pub(crate) certificate: String,
}

impl Presenting {
    /// `certificate`, whose key is `key`.
    ///
    /// # Errors
    ///
    /// Where the two do not belong together, or its encryption cannot be set up.
    pub fn with(
        certificate: CertificateDer<'static>,
        key: PrivateKeyDer<'static>,
    ) -> Result<Self, String> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let sha256 = sha256(certificate.as_ref());
        let mut config = rustls::ServerConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .and_then(|config| {
                config
                    .with_no_client_auth()
                    .with_single_cert(vec![certificate], key)
            })
            .map_err(|why| format!("the certificate cannot be presented: {why}"))?;
        config.send_tls13_tickets = 0;
        Ok(Self {
            encrypting: TlsAcceptor::from(Arc::new(config)),
            certificate: sha256,
        })
    }
}

#[cfg(test)]
mod tests;
