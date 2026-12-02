//! Where an `ssh://` endpoint's engine is, as the system `ssh` is told it.

use std::fmt;

use super::Failure;
use lemonfiber_error::withheld::without_credentials;

/// The scheme an endpoint reached over SSH is written with.
const SCHEME: &str = "ssh://";

/// The lowest port a destination may name.
const FIRST_PORT: u16 = 1;

/// The login, host and port an `ssh://` endpoint names, each held to what an ssh destination allows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    /// The login, where the endpoint names one.
    pub user: Option<String>,
    /// The host name or address, without the brackets an IPv6 address is written in.
    pub host: String,
    /// The port, where the endpoint names one.
    pub port: Option<u16>,
}

impl Destination {
    /// The destination this `ssh://` endpoint names, or the refusal naming what it carries that no ssh destination may.
    ///
    /// # Errors
    ///
    /// [`Failure::Misshapen`] for an endpoint with a password, a path, a query or a fragment,
    /// a user or host beginning with `-` or holding anything outside an ssh destination, or a port that is not a number.
    pub fn within(endpoint: &str) -> Result<Self, Failure> {
        parsed(endpoint).map_err(|why| Failure::Misshapen {
            endpoint: without_credentials(endpoint),
            why: why.to_string(),
        })
    }
}

/// Which part of a destination a fault was found in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    User,
    Host,
}

impl fmt::Display for Part {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::User => "user",
            Self::Host => "host",
        })
    }
}

/// What an `ssh://` endpoint carries that no ssh destination may.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Misshapen {
    NotSsh,
    Password,
    Path,
    Query,
    Fragment,
    Empty(Part),
    Dash(Part),
    Whitespace(Part),
    Control(Part),
    Disallowed(Part, char),
    Port,
}

impl fmt::Display for Misshapen {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotSsh => write!(formatter, "it does not begin with {SCHEME}"),
            Self::Password => formatter.write_str("it carries a password, and ssh takes none"),
            Self::Path => formatter.write_str("it carries a path after the host"),
            Self::Query => formatter.write_str("it carries a query after the host"),
            Self::Fragment => formatter.write_str("it carries a fragment after the host"),
            Self::Empty(part) => write!(formatter, "its {part} is empty"),
            Self::Dash(part) => write!(formatter, "its {part} begins with -"),
            Self::Whitespace(part) => write!(formatter, "its {part} holds whitespace"),
            Self::Control(part) => write!(formatter, "its {part} holds a control character"),
            Self::Disallowed(part, character) => write!(
                formatter,
                "its {part} holds {character:?}, which an ssh destination does not allow"
            ),
            Self::Port => write!(
                formatter,
                "its port is not a number from {FIRST_PORT} to {}",
                u16::MAX
            ),
        }
    }
}

fn parsed(endpoint: &str) -> Result<Destination, Misshapen> {
    let rest = endpoint.strip_prefix(SCHEME).ok_or(Misshapen::NotSsh)?;
    let (authority, after) = rest
        .find(['/', '?', '#'])
        .map_or((rest, ""), |at| rest.split_at(at));
    nothing_after(after)?;
    let (user, hostport) = match authority.split_once('@') {
        Some((login, hostport)) => {
            if login.contains(':') {
                return Err(Misshapen::Password);
            }
            (Some(held(login, Part::User, plain)?), hostport)
        }
        None => (None, authority),
    };
    let (host, port) = located(hostport)?;
    Ok(Destination {
        user: user.map(str::to_owned),
        host: host.to_owned(),
        port,
    })
}

fn nothing_after(after: &str) -> Result<(), Misshapen> {
    let (path, rest) = after
        .find(['?', '#'])
        .map_or((after, ""), |at| after.split_at(at));
    if !matches!(path, "" | "/") {
        return Err(Misshapen::Path);
    }
    match rest.chars().next() {
        None => Ok(()),
        Some('?') => Err(Misshapen::Query),
        Some(_) => Err(Misshapen::Fragment),
    }
}

fn located(hostport: &str) -> Result<(&str, Option<u16>), Misshapen> {
    if let Some(bracketed) = hostport.strip_prefix('[') {
        let (address, after) = bracketed
            .split_once(']')
            .ok_or(Misshapen::Disallowed(Part::Host, '['))?;
        let port = match after.strip_prefix(':') {
            Some(port) => Some(numbered(port)?),
            None if after.is_empty() => None,
            None => return Err(first_fault(after, Part::Host, |_| false)),
        };
        return Ok((held(address, Part::Host, addressed)?, port));
    }
    let (host, port) = match hostport.rsplit_once(':') {
        Some((host, port)) => (host, Some(numbered(port)?)),
        None => (hostport, None),
    };
    Ok((held(host, Part::Host, plain)?, port))
}

fn numbered(port: &str) -> Result<u16, Misshapen> {
    if port.is_empty() || !port.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Misshapen::Port);
    }
    port.parse::<u16>()
        .ok()
        .filter(|number| *number >= FIRST_PORT)
        .ok_or(Misshapen::Port)
}

fn held(value: &str, part: Part, allowed: fn(char) -> bool) -> Result<&str, Misshapen> {
    if value.is_empty() {
        return Err(Misshapen::Empty(part));
    }
    if value.starts_with('-') {
        return Err(Misshapen::Dash(part));
    }
    if value.chars().all(allowed) {
        Ok(value)
    } else {
        Err(first_fault(value, part, allowed))
    }
}

fn first_fault(value: &str, part: Part, allowed: fn(char) -> bool) -> Misshapen {
    match value.chars().find(|character| !allowed(*character)) {
        Some(character) if character.is_whitespace() => Misshapen::Whitespace(part),
        Some(character) if character.is_control() => Misshapen::Control(part),
        Some(character) => Misshapen::Disallowed(part, character),
        None => Misshapen::Empty(part),
    }
}

fn plain(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '-' | '.' | '_')
}

fn addressed(character: char) -> bool {
    character.is_ascii_hexdigit() || matches!(character, ':' | '.')
}

#[cfg(test)]
mod tests;
