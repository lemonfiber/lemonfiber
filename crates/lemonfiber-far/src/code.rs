//! What the command that starts the far end carries: where the stack is called, the
//! certificate it presents there, the one server beside the far end, and a secret that works
//! once. It holds no key.

use std::fmt;
use std::net::{IpAddr, UdpSocket};

use lemonfiber_pinned::is_pin;
use lemonfiber_ports::random::Random;

use crate::{hexadecimal, is_hexadecimal};

/// How many random bytes the secret is made of.
const SECRET: usize = 16;

/// What parts one half of it from the next.
const BETWEEN: char = ',';

/// The names that stand for the machine the far end runs on: from outside a container, and
/// from inside one.
const THIS_MACHINE: [&str; 2] = ["localhost", "host.docker.internal"];

/// What one command carries.
#[derive(Clone, PartialEq, Eq)]
pub struct Code {
    /// Where the stack is called: a host and a port.
    pub stack: String,
    /// The SHA-256 of the certificate the stack presents there.
    pub certificate: String,
    /// The one server beside the far end: a host that stands for that machine, and a port.
    pub server: String,
    /// The secret.
    pub secret: String,
}

impl fmt::Debug for Code {
    fn fmt(&self, into: &mut fmt::Formatter<'_>) -> fmt::Result {
        into.debug_struct("Code")
            .field("stack", &self.stack)
            .field("server", &self.server)
            .finish_non_exhaustive()
    }
}

impl fmt::Display for Code {
    fn fmt(&self, into: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            stack,
            certificate,
            server,
            secret,
        } = self;
        write!(
            into,
            "{stack}{BETWEEN}{certificate}{BETWEEN}{server}{BETWEEN}{secret}"
        )
    }
}

impl Code {
    /// What `text` carries.
    ///
    /// # Errors
    ///
    /// Which part of it does not read, never what it holds.
    pub fn read(text: &str) -> Result<Self, &'static str> {
        let parts: Vec<&str> = text.trim().split(BETWEEN).collect();
        let [stack, certificate, server, secret] = parts.as_slice() else {
            return Err("the code is not whole");
        };
        if placed(stack).is_none() {
            return Err("the code names no address of the stack");
        }
        if !is_pin(certificate) {
            return Err("the code names no certificate of the stack");
        }
        if placed(server).is_none() {
            return Err("the code names no media server");
        }
        if !is_hexadecimal(secret, SECRET * 2) {
            return Err("the code holds no secret");
        }
        Ok(Self {
            stack: (*stack).to_owned(),
            certificate: (*certificate).to_owned(),
            server: (*server).to_owned(),
            secret: (*secret).to_owned(),
        })
    }
}

/// A new secret, where `random` gives one.
#[must_use]
pub fn secret(random: &dyn Random) -> Option<String> {
    random.bytes(SECRET).map(|bytes| hexadecimal(&bytes))
}

/// The host and the port `text` writes.
#[must_use]
pub fn placed(text: &str) -> Option<(&str, u16)> {
    let (host, port) = text.rsplit_once(':')?;
    let port = port.parse().ok().filter(|port| *port != 0)?;
    let bare = host
        .strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'));
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b".-_".contains(&byte);
    let reads = match bare {
        Some(six) => six.parse::<std::net::Ipv6Addr>().is_ok(),
        None => !host.is_empty() && host.bytes().all(plain),
    };
    reads.then_some((bare.unwrap_or(host), port))
}

/// Whether `host`, found at `ip`, is the machine this runs on.
pub(crate) fn beside(host: &str, ip: IpAddr) -> bool {
    THIS_MACHINE.contains(&host) || ip.is_loopback() || UdpSocket::bind((ip, 0)).is_ok()
}

#[cfg(test)]
mod tests;
