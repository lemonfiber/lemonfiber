//! The address the operator gives their own server, used as they wrote it.
//!
//! It is read to be refused and never to be put right: nothing is added to it, left out of
//! it or guessed at but the space around it and a slash at its end.

use std::net::{Ipv4Addr, Ipv6Addr};

use url::{Host, Url};

/// The name a machine knows itself by, and every name beneath it.
const LOCAL: &str = "localhost";

/// An address as the operator gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Address {
    written: String,
    encrypted: bool,
}

/// Why what the operator gave is no address to reach their server at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unusable {
    /// It is not a whole `http` or `https` address and nothing more.
    NotOne,
    /// It names a computer to that computer itself, and nothing to a container or a phone.
    ItselfAlone,
}

impl Address {
    /// `given` as an address.
    ///
    /// # Errors
    ///
    /// Why it is none.
    pub(crate) fn read(given: &str) -> Result<Self, Unusable> {
        let written = given.trim().trim_end_matches('/');
        let url = Url::parse(written).map_err(|_| Unusable::NotOne)?;
        let encrypted = match url.scheme() {
            "https" => true,
            "http" => false,
            _ => return Err(Unusable::NotOne),
        };
        let bare = url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none();
        let host = url.host().filter(|_| bare && !strays(written));
        match host {
            None => Err(Unusable::NotOne),
            Some(host) if itself_alone(&host) => Err(Unusable::ItselfAlone),
            Some(host) if !in_full(written, &url) || nowhere(&host) => Err(Unusable::NotOne),
            Some(_) => Ok(Self {
                written: written.to_owned(),
                encrypted,
            }),
        }
    }

    /// As it was given.
    pub(crate) fn as_str(&self) -> &str {
        &self.written
    }

    /// `path`, which starts with `/`, beneath it.
    pub(crate) fn beneath(&self, path: &str) -> String {
        format!("{}{path}", self.written)
    }

    /// The port it is reached at.
    pub(crate) fn port(&self) -> Option<u16> {
        Url::parse(&self.written)
            .ok()
            .and_then(|url| url.port_or_known_default())
    }

    /// Whether what crosses to it is encrypted.
    pub(crate) const fn encrypted(&self) -> bool {
        self.encrypted
    }
}

/// Whether `written` holds a step of a path that means another step, or a character no
/// address holds, either of which would be read as something other than what is written.
fn strays(written: &str) -> bool {
    written
        .chars()
        .any(|letter| letter == '\\' || letter.is_whitespace() || letter.is_control())
        || written
            .to_ascii_lowercase()
            .replace("%2e", ".")
            .split('/')
            .any(|step| step == "." || step == "..")
}

/// Whether `written` writes all that `url` was read from it to be, nothing of it completed or
/// written otherwise, which the line would refuse to carry to.
fn in_full(written: &str, url: &Url) -> bool {
    let Some((scheme, rest)) = written.split_once("://") else {
        return false;
    };
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let ported = authority
        .rsplit_once(':')
        .filter(|(_, port)| !port.ends_with(']'));
    let (host, port) = ported.map_or((authority, None), |(host, port)| (host, Some(port)));
    let host = url.host().is_some_and(|read| match read {
        Host::Domain(name) => host.eq_ignore_ascii_case(name),
        Host::Ipv4(ip) => host.parse::<Ipv4Addr>() == Ok(ip),
        Host::Ipv6(ip) => {
            let inner = host.strip_prefix('[').and_then(|it| it.strip_suffix(']'));
            inner.is_some_and(|inner| inner.parse::<Ipv6Addr>() == Ok(ip))
        }
    });
    let read = url.port_or_known_default().map(|port| port.to_string());
    scheme.eq_ignore_ascii_case(url.scheme())
        && host
        && port.is_none_or(|port| read.as_deref() == Some(port))
        && (path.is_empty() || path == url.path())
}

/// Whether no server of a household stands at `host`: an address of a link alone, one for
/// many and one for everybody.
fn nowhere(host: &Host<&str>) -> bool {
    let v4 = |ip: Ipv4Addr| ip.is_link_local() || ip.is_multicast() || ip.is_broadcast();
    match host {
        Host::Domain(_) => false,
        Host::Ipv4(ip) => v4(*ip),
        Host::Ipv6(ip) => {
            ip.is_unicast_link_local() || ip.is_multicast() || ip.to_ipv4_mapped().is_some_and(v4)
        }
    }
}

/// Whether `host` names a computer to that computer alone.
fn itself_alone(host: &Host<&str>) -> bool {
    match host {
        Host::Domain(name) => {
            let name = name.trim_end_matches('.');
            name == LOCAL
                || name
                    .strip_suffix(LOCAL)
                    .is_some_and(|before| before.ends_with('.'))
        }
        Host::Ipv4(address) => address.is_loopback() || address.is_unspecified(),
        Host::Ipv6(address) => {
            address.is_loopback()
                || address.is_unspecified()
                || address
                    .to_ipv4_mapped()
                    .is_some_and(|mapped| mapped.is_loopback() || mapped.is_unspecified())
        }
    }
}

#[cfg(test)]
mod tests;
