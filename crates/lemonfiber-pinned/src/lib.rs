//! A client that reaches a service only over TLS, and only where the certificate it
//! presents is one whose SHA-256 the client was handed.
//!
//! A certificate the core makes for a service inside the stack is signed by no authority,
//! so it is judged by its SHA-256 alone: SHA-256 over the end-entity certificate's DER
//! encoding, in lower-case hexadecimal, the form every pin lemonfiber hands out is written
//! in. A certificate whose SHA-256 is not among the pins is refused before anything is
//! sent, and every signature the handshake makes with an accepted one is still checked.
//! Nothing else is trusted: no public root, no proxy named in the environment, and no
//! redirect to anywhere else.

use std::time::Duration;

#[cfg(any(test, feature = "certificate"))]
pub mod certificate;
#[cfg(any(test, feature = "test-support"))]
pub mod fake;
mod https;

pub use https::Https;
pub use lemonfiber_pin::{is_pin, sha256};

/// A client reaching only HTTPS, accepting only a certificate among `pins`, following no
/// redirect, taking no proxy from the environment, and giving the server `within` to
/// answer where it is given a bound; nothing where no certificate is pinned, so nothing is
/// reachable, or where TLS could not be set up.
#[must_use]
pub fn client(pins: &[String], within: Option<Duration>) -> Option<reqwest::Client> {
    building(pins, within)?.build().ok()
}

/// What [`client`] builds its client from; nothing where it builds none.
fn building(pins: &[String], within: Option<Duration>) -> Option<reqwest::ClientBuilder> {
    let config = lemonfiber_pin::config(pins)?;
    let builder = reqwest::Client::builder()
        .tls_backend_preconfigured(config)
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy();
    Some(match within {
        Some(within) => builder.timeout(within),
        None => builder,
    })
}

/// Whether a handshake to `base` presents exactly the certificate whose SHA-256 is `pin`,
/// the server given `within` to answer.
///
/// Any answer the server makes over that handshake counts, whatever its status: the
/// question is what it presents, not what it serves.
pub async fn presents(base: &Https, pin: &str, within: Duration) -> bool {
    presented(base, pin, within).await.is_some()
}

/// The DER encoding of the certificate a handshake to `base` presents, where its SHA-256 is
/// `pin`, the server given `within` to answer; nothing where it presents another or none.
///
/// It is read as [`presents`] reads it, for a caller handing the certificate to what trusts
/// a whole one rather than its SHA-256.
pub async fn presented(base: &Https, pin: &str, within: Duration) -> Option<Vec<u8>> {
    let client = building(&[pin.to_owned()], Some(within))?
        .tls_info(true)
        .build()
        .ok()?;
    let answered = client.head(base.as_url().clone()).send().await.ok()?;
    answered
        .extensions()
        .get::<reqwest::tls::TlsInfo>()?
        .peer_certificate()
        .map(<[u8]>::to_vec)
}

#[cfg(test)]
mod tests;
