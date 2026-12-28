use super::{der, made_out_to, pem};
use crate::fake::tls;

/// A certificate made out to `localhost`, as the core's own is.
const LOCALHOST: &str = include_str!("localhost.pem");

/// One made out to nothing.
const NOBODY: &str = include_str!("nobody.pem");

/// One made out to an IPv6 address.
const SIX: &str = include_str!("six.pem");

/// One made out to a name no server is reached by, an email address.
const MAILED: &str = include_str!("mailed.pem");

fn named(text: &str) -> Option<String> {
    made_out_to(&der(text).unwrap_or_default())
}

#[test]
fn a_certificate_is_checked_as_the_first_name_or_address_it_is_made_out_to() {
    assert_eq!(named(LOCALHOST).as_deref(), Some("localhost"));
    assert_eq!(named(SIX).as_deref(), Some("::1"));
    assert_eq!(named(NOBODY), None);
    assert_eq!(named(MAILED), None);
    assert_eq!(made_out_to(b"no certificate"), None);
}

#[tokio::test]
async fn a_certificate_made_out_to_an_address_is_checked_as_it() {
    let served = tls(axum::Router::new());
    assert_eq!(
        served
            .and_then(|served| made_out_to(&served.certificate))
            .as_deref(),
        Some("127.0.0.1")
    );
}

#[test]
fn a_certificate_is_written_in_the_lines_pem_has_and_read_back_whole() {
    let read = der(LOCALHOST).unwrap_or_default();
    assert!(!read.is_empty());
    assert_eq!(pem(&read), LOCALHOST);
    assert_eq!(der("no block"), None);
    assert_eq!(der("-----BEGIN CERTIFICATE-----\nAAAA"), None);
}
