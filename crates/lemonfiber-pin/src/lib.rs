//! A certificate judged by its SHA-256 alone, and how a connection that accepts no other is
//! encrypted.
//!
//! The SHA-256 is taken over the certificate's DER encoding and written in lower-case
//! hexadecimal. Every signature a handshake makes with an accepted certificate is still
//! checked. No authority, name or date is asked about.

use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, DigitallySignedStruct, SignatureScheme};

/// How many lower-case hexadecimal digits a certificate's SHA-256 is written in.
const DIGITS: usize = 64;

/// The SHA-256 of `der`, a certificate's DER encoding, in lower-case hexadecimal: the form
/// a pin is written in.
#[must_use]
pub fn sha256(der: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, der)
        .as_ref()
        .iter()
        .fold(String::with_capacity(DIGITS), |mut out, byte| {
            use std::fmt::Write as _;
            let _ = write!(out, "{byte:02x}");
            out
        })
}

/// Whether `text` is written as a pin is: a SHA-256 in lower-case hexadecimal.
#[must_use]
pub fn is_pin(text: &str) -> bool {
    text.len() == DIGITS
        && text
            .bytes()
            .all(|digit| digit.is_ascii_digit() || (b'a'..=b'f').contains(&digit))
}

/// A verifier accepting only a certificate among `pins`, and checking every signature the
/// handshake makes with it with the provider's own algorithms.
#[derive(Debug)]
struct Pinned {
    /// The SHA-256 of each certificate accepted.
    pins: Vec<String>,
    /// Whose algorithms check the handshake's signatures.
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if self.pins.contains(&sha256(end_entity.as_ref())) {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(
                CertificateError::ApplicationVerificationFailure,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// How a connection accepting only a certificate among `pins` is encrypted; nothing where no
/// certificate is pinned, or where TLS could not be set up.
#[must_use]
pub fn config(pins: &[String]) -> Option<rustls::ClientConfig> {
    if pins.is_empty() {
        return None;
    }
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()
        .ok()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Pinned {
            pins: pins.to_vec(),
            provider,
        }))
        .with_no_client_auth();
    Some(config)
}

#[cfg(test)]
mod tests;
