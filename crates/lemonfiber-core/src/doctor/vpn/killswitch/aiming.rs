//! What the download client is asked to reach by address, so a name is looked up only while
//! the tunnel stands.
//!
//! A name looked up with the tunnel away says nothing: the lookup goes the way the tunnel
//! went, and fails or waits while traffic to an address could still leave. A peer is reached
//! by its address, so that is how the client is asked.

use std::net::IpAddr;

use super::command;

/// Seconds one connection is given: two of them, one of each family, fit in what the client
/// is asked within.
const CONNECTS_SECONDS: u8 = 2;

/// Each family a host's addresses are looked up in.
pub(super) const DATABASES: [&str; 2] = ["ahostsv4", "ahostsv6"];

/// The host and the port the address service `echo` is asked at.
pub(super) fn host_of(echo: &str) -> Option<(&str, u16)> {
    let (scheme, rest) = echo.split_once("://")?;
    let default = if scheme == "http" { 80 } else { 443 };
    let authority = rest.split(['/', '?', '#']).next()?;
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (authority, default),
    };
    (!host.is_empty()).then_some((host, port))
}

/// The command that lists the addresses of `host` in `database`.
pub(super) fn look_up(database: &str, host: &str) -> Vec<String> {
    command(["getent", database, host])
}

/// The first address of `listed`, as [`look_up`] lists them, one of the older family written
/// as one of the newer passed over.
pub(super) fn first_of(listed: &str) -> Option<IpAddr> {
    listed
        .split_whitespace()
        .next()?
        .parse::<IpAddr>()
        .ok()
        .filter(|address| address.to_canonical() == *address)
}

/// The command that connects to `address` at `port` and sends nothing.
pub(super) fn connect(address: IpAddr, port: u16) -> Vec<String> {
    command([
        "nc",
        "-z",
        "-w",
        &CONNECTS_SECONDS.to_string(),
        &address.to_string(),
        &port.to_string(),
    ])
}

/// What came of asking the client with the tunnel away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Left {
    /// No address it reached before was reached.
    Nothing,
    /// It still reached this address.
    To(IpAddr),
    /// It was not asked, or did not answer.
    Unasked,
}

#[cfg(test)]
mod tests;
