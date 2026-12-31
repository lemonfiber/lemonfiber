//! What the download client is asked to reach by address, so a name is looked up only while
//! the tunnel stands.
//!
//! A name looked up with the tunnel away says nothing: the lookup goes the way the tunnel
//! went, and fails or waits while traffic to an address could still leave. A peer is reached
//! by its address, so that is how the client is asked.

use std::net::IpAddr;

use super::command;
use crate::doctor::vpn::VpnCheck;
use crate::ports::docker::Container;

/// Seconds one connection is given: two of them, one of each family, fit in what the client
/// is asked within.
const CONNECTS_SECONDS: u8 = 2;

/// Each family a host's addresses are looked up in.
const DATABASES: [&str; 2] = ["ahostsv4", "ahostsv6"];

/// The host and the port the address service `echo` is asked at.
fn host_of(echo: &str) -> Option<(&str, u16)> {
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
fn look_up(database: &str, host: &str) -> Vec<String> {
    command(["getent", database, host])
}

/// The first address of `listed`, as [`look_up`] lists them, one of the older family written
/// as one of the newer passed over.
fn first_of(listed: &str) -> Option<IpAddr> {
    listed
        .split_whitespace()
        .next()?
        .parse::<IpAddr>()
        .ok()
        .filter(|address| address.to_canonical() == *address)
}

/// The command that connects to `address` at `port` and sends nothing.
fn connect(address: IpAddr, port: u16) -> Vec<String> {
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

impl VpnCheck {
    /// The addresses of the address service `echo`, one of each family at most, that `client`
    /// reaches now, each with the port.
    pub(super) async fn aims(&self, client: &Container, echo: &str) -> Vec<(IpAddr, u16)> {
        let mut aims = Vec::new();
        let Some((host, port)) = host_of(echo) else {
            return aims;
        };
        for database in DATABASES {
            let listed = self.printed(client, &look_up(database, host)).await;
            let found = first_of(&listed.unwrap_or_default()).map(|address| (address, port));
            if let Left::To(address) = self.left(client, found.as_slice()).await {
                aims.push((address, port));
            }
        }
        aims
    }

    /// What comes of asking `client` to reach each of `aims` in turn.
    pub(super) async fn left(&self, client: &Container, aims: &[(IpAddr, u16)]) -> Left {
        for (address, port) in aims {
            let asked = connect(*address, *port);
            let answered = self.engine.exec(&client.id, &asked).await;
            match answered.map(|output| output.status == Some(0)) {
                Ok(true) => return Left::To(*address),
                Ok(false) => {}
                Err(_) => return Left::Unasked,
            }
        }
        Left::Nothing
    }
}

#[cfg(test)]
mod tests;
