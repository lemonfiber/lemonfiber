//! The addresses a service answers at, held by the setting its manifest marks `reached_at`:
//! those the household reaches it at, which lemonfiber fills in, and those its operator
//! names beside them.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv6Addr};

use super::{Constant, Container, Setting, Value};

/// The operator's whole value where the service is to answer at any address.
pub const ANYWHERE: &str = "*";

/// What stands between two addresses.
const BETWEEN: &str = ",";

/// Each entry of `text`, without the space around it.
pub fn entries(text: &str) -> impl Iterator<Item = &str> {
    text.split(BETWEEN)
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
}

/// The variable of `env` holding the addresses its service answers at, by name, with the
/// setting its operator names more in, where it has one.
#[must_use]
pub fn marked(env: &BTreeMap<String, Value>) -> Option<(&str, &Setting)> {
    all(env).next()
}

/// Each variable of `env` marked as holding the addresses its service answers at.
fn all(env: &BTreeMap<String, Value>) -> impl Iterator<Item = (&str, &Setting)> {
    env.iter().filter_map(|(name, value)| match value {
        Value::Setting(setting) if setting.reached_at => Some((name.as_str(), setting)),
        _ => None,
    })
}

/// Whether `text` has a service answer at any address.
#[must_use]
pub fn is_anywhere(text: &str) -> bool {
    text.trim() == ANYWHERE
}

/// Whether `text` is a port.
fn is_port(text: &str) -> bool {
    text.bytes().all(|digit| digit.is_ascii_digit())
        && text.parse::<u16>().is_ok_and(|port| port > 0)
}

/// Whether `text` is a host name: labels of letters, digits and `-`, joined by dots.
fn is_name(text: &str) -> bool {
    text.split('.').all(|label| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    })
}

/// Whether `entry` is one address: a host name or an IP address, with or without a port,
/// an IPv6 one in brackets where a port follows it.
fn is_address(entry: &str) -> bool {
    if entry.parse::<IpAddr>().is_ok() {
        return true;
    }
    if let Some(bracketed) = entry.strip_prefix('[') {
        return bracketed.split_once(']').is_some_and(|(host, after)| {
            host.parse::<Ipv6Addr>().is_ok()
                && (after.is_empty() || after.strip_prefix(':').is_some_and(is_port))
        });
    }
    match entry.split_once(':') {
        Some((host, port)) => is_name(host) && is_port(port),
        None => is_name(entry),
    }
}

/// Each entry of `text` that is no address, where it does not have the service answer at
/// any.
#[must_use]
pub fn strays(text: &str) -> Vec<String> {
    if is_anywhere(text) {
        return Vec::new();
    }
    entries(text)
        .filter(|entry| !is_address(entry))
        .map(str::to_owned)
        .collect()
}

/// `host` at `port`, an IPv6 address in brackets.
#[must_use]
pub fn at_port(host: &str, port: u16) -> String {
    if host.parse::<Ipv6Addr>().is_ok() {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

/// What a variable holding the addresses its service answers at is written as: each address
/// of `reached`, then each `named` holds, each once and in lower case, as a browser asks for
/// it; and `named` alone where it has the service answer at any.
#[must_use]
pub fn written(reached: &[String], named: &str) -> String {
    if is_anywhere(named) {
        return ANYWHERE.to_owned();
    }
    let mut addresses: Vec<String> = Vec::new();
    for address in reached
        .iter()
        .map(String::as_str)
        .chain(entries(named))
        .filter(|entry| is_address(entry))
        .map(str::to_ascii_lowercase)
    {
        if !addresses.contains(&address) {
            addresses.push(address);
        }
    }
    addresses.join(BETWEEN)
}

/// Each variable of `container` marked `reached_at` in a way that says nothing of where its
/// service answers, by name, and why.
pub(super) fn unfit(container: &Container<'_>) -> Vec<(String, String)> {
    let unreached = container.port.is_none() || container.reached.loopback;
    all(container.env)
        .enumerate()
        .flat_map(|(place, (name, setting))| {
            let beside = setting.one_of.is_some()
                || !setting.needs.is_empty()
                || setting.recorded_with.is_some();
            let default = match &setting.default {
                Constant::Text(text) if is_anywhere(text) => vec![text.clone()],
                other => strays(&other.text()),
            };
            [
                unreached.then(|| {
                    "holds the addresses the service answers at, and the household does not \
                     reach the service"
                        .to_owned()
                }),
                (place > 0).then(|| {
                    "holds the addresses the service answers at, which another of its variables \
                     holds"
                        .to_owned()
                }),
                beside.then(|| {
                    "holds the addresses the service answers at, and may declare no one_of, needs \
                     or recorded_with beside reached_at"
                        .to_owned()
                }),
                (!default.is_empty()).then(|| {
                    format!(
                        "defaults to {}, and a manifest may name only host names and IP \
                         addresses, each with or without a port",
                        default.join(BETWEEN)
                    )
                }),
            ]
            .into_iter()
            .flatten()
            .map(|why| (name.to_owned(), why))
            .collect::<Vec<_>>()
        })
        .collect()
}

#[cfg(test)]
mod tests;
