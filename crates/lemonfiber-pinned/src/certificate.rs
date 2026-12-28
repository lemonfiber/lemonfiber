//! A pinned certificate handed on whole, to a service that trusts one it is given: the name
//! it is checked as, and its PEM encoding.

use std::net::{Ipv4Addr, Ipv6Addr};

use base64::Engine as _;
use x509_parser::extensions::GeneralName;
use x509_parser::prelude::{FromDer as _, X509Certificate};

/// The line a PEM block of a certificate begins with.
const BEGINS: &str = "-----BEGIN CERTIFICATE-----";

/// The line it ends with.
const ENDS: &str = "-----END CERTIFICATE-----";

/// How many characters a line of a PEM block holds.
const LINE: usize = 64;

/// The first name or address `der` is made out to, which whoever trusts it checks it as:
/// nothing where it is no certificate or is made out to none.
#[must_use]
pub fn made_out_to(der: &[u8]) -> Option<String> {
    let (_, certificate) = X509Certificate::from_der(der).ok()?;
    let names = certificate.subject_alternative_name().ok()??;
    names
        .value
        .general_names
        .iter()
        .find_map(|name| match name {
            GeneralName::DNSName(name) => Some((*name).to_owned()),
            GeneralName::IPAddress(bytes) => <[u8; 4]>::try_from(*bytes)
                .map(|four| Ipv4Addr::from(four).to_string())
                .or_else(|_| {
                    <[u8; 16]>::try_from(*bytes).map(|sixteen| Ipv6Addr::from(sixteen).to_string())
                })
                .ok(),
            _ => None,
        })
}

/// `der` as a PEM block.
#[must_use]
pub fn pem(der: &[u8]) -> String {
    let mut text = format!("{BEGINS}\n");
    for (at, letter) in base64::engine::general_purpose::STANDARD
        .encode(der)
        .chars()
        .enumerate()
    {
        if at > 0 && at % LINE == 0 {
            text.push('\n');
        }
        text.push(letter);
    }
    text.push('\n');
    text.push_str(ENDS);
    text.push('\n');
    text
}

/// The certificate the PEM block `text` holds, as DER; nothing where it holds none.
#[must_use]
pub fn der(text: &str) -> Option<Vec<u8>> {
    let (_, after) = text.split_once(BEGINS)?;
    let (body, _) = after.split_once(ENDS)?;
    let joined: String = body.split_whitespace().collect();
    base64::engine::general_purpose::STANDARD
        .decode(joined)
        .ok()
}

#[cfg(test)]
mod tests;
