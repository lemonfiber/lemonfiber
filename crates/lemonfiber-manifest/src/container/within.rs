//! A secret written into the URL a service reads it in (`ARCH-R931`).

use super::choices::Reading;
use super::values::Value;

/// Where a URL a secret is written into holds it.
pub const PLACE: &str = "{secret}";

/// Each byte a secret keeps as it is inside a URL: RFC 3986's unreserved characters.
const UNRESERVED: &[u8] = b"-._~";

/// Each byte beside a letter or a digit a URL's scheme may hold (RFC 3986).
const SCHEME: &[u8] = b"+.-";

/// The digits a percent-encoded byte is written in.
const HEX: &[u8; 16] = b"0123456789ABCDEF";

/// `within` with `value` written at its `{secret}`, every byte of `value` but the
/// unreserved ones percent-encoded.
#[must_use]
pub fn written(within: &str, value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || UNRESERVED.contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(hex(byte >> 4));
            encoded.push(hex(byte & 0x0f));
        }
    }
    within.replacen(PLACE, &encoded, 1)
}

/// The upper-case hexadecimal digit of `nibble`.
fn hex(nibble: u8) -> char {
    char::from(HEX.get(usize::from(nibble)).copied().unwrap_or(b'0'))
}

/// Every `within` of `services` that is not a URL with a scheme holding `{secret}` once, in
/// its user or password, each as where and what.
#[must_use]
pub fn broken(services: &[Reading<'_>]) -> Vec<(String, String)> {
    services
        .iter()
        .flat_map(|reading| {
            reading.env.iter().filter_map(move |(name, value)| {
                let Value::Secret(of) = value else {
                    return None;
                };
                let within = of.within.as_deref()?;
                refused(within).map(|message| {
                    (
                        format!("service {}.env.{name}.within", reading.service),
                        message,
                    )
                })
            })
        })
        .collect()
}

/// Why `within` cannot hold a secret, where it cannot.
fn refused(within: &str) -> Option<String> {
    let Some((scheme, rest)) = within.split_once("://") else {
        return Some(format!("{within:?} is not a URL with a scheme"));
    };
    let schemed = scheme
        .bytes()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && scheme
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || SCHEME.contains(&byte));
    if !schemed {
        return Some(format!("{within:?} is not a URL with a scheme"));
    }
    let held = within.matches(PLACE).count();
    if held != 1 {
        return Some(format!(
            "holds {PLACE} {held} times, and it names where its secret is written exactly once"
        ));
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let userinfo = authority.rsplit_once('@').map(|(user, _)| user);
    if !userinfo.is_some_and(|user| user.contains(PLACE)) {
        return Some(format!(
            "holds {PLACE} outside the URL's user and password, the only place a secret is \
             written into"
        ));
    }
    None
}

#[cfg(test)]
mod tests;
