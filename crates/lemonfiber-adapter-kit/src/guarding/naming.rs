//! The names an operation is asked with, which its refusal may say.

use std::collections::{BTreeSet, HashSet};
use std::net::Ipv6Addr;

use lemonfiber_contract::carrying::HARMLESS;
use lemonfiber_contract::wire;
use lemonfiber_error::withheld::path_keys;
use serde_json::Value;

use crate::presented::repeats_any;

/// Each field a name stands in.
const NAME: &str = "name";

/// The field a host stands in.
const HOST: &str = "host";

/// Each field a folder stands in.
const FOLDERS: &[&str] = &["folder", "path", "root_folder"];

/// Each field beside [`HARMLESS`] that holds no secret: a number, one of a few words, or the name
/// of a profile or a route.
const PLAIN: &[&str] = &[
    "base", "kind", "port", "profile", "protocol", "sort", "which",
];

/// The shortest text a name may not hold.
const TELLING: usize = 4;

/// What a request holds, in lower case where it may be a secret.
#[derive(Default)]
struct Sorted {
    names: HashSet<String>,
    others: BTreeSet<String>,
}

/// Each name, host and folder `asked`, the body of a request, holds. One is left out where it may
/// repeat anything else the request holds, or carries a login.
pub(super) fn names(asked: &[u8]) -> HashSet<String> {
    let mut sorted = Sorted::default();
    if let Ok(asked) = wire::asked::<Value>(asked) {
        sorted.sort(&asked, "");
    }
    let Sorted { mut names, others } = sorted;
    names.retain(|name| !may_repeat(name, &others));
    names
}

impl Sorted {
    /// Sort what `held`, which stands in `field`, holds.
    fn sort(&mut self, held: &Value, field: &str) {
        match held {
            Value::String(text) if may_be_said(field, text) => {
                self.names.insert(text.clone());
            }
            Value::String(text) if is_a_name(field) => self.hold(text),
            Value::String(text) => self.doubt(field, text),
            Value::Number(number) => self.doubt(field, &number.to_string()),
            Value::Array(held) => held.iter().for_each(|one| self.sort(one, field)),
            Value::Object(held) => held.iter().for_each(|(named, one)| {
                self.doubt(named, named);
                self.sort(one, named);
            }),
            Value::Null | Value::Bool(_) => {}
        }
    }

    /// Hold every name against `text`, unless `field` is known to hold no secret.
    fn doubt(&mut self, field: &str, text: &str) {
        let is_harmless = HARMLESS.contains(&field) || PLAIN.contains(&field);
        if !is_harmless || carries_a_login(text) {
            self.hold(text);
        }
    }

    /// Hold every name against `text`, and against each part of it that may be a secret by itself:
    /// a login, a value of a query, and a key in a path.
    fn hold(&mut self, text: &str) {
        let after_scheme = text.split_once("://").map_or(text, |(_, after)| after);
        let login = after_scheme.rsplit_once('@').map_or("", |(login, _)| login);
        let query = text.split_once('?').map_or("", |(_, query)| query);
        let parts = [text, login]
            .into_iter()
            .chain(login.split(':'))
            .chain(query.split('&').flat_map(|pair| pair.splitn(2, '=')))
            .chain(path_keys(after_scheme));
        self.others.extend(
            parts
                .filter(|part| !part.is_empty())
                .map(str::to_ascii_lowercase),
        );
    }
}

/// Whether a name, a host or a folder stands in `field`.
fn is_a_name(field: &str) -> bool {
    field == NAME || field == HOST || FOLDERS.contains(&field)
}

/// Whether `text`, which stands in `field`, is a name, a host or a folder and nothing more.
fn may_be_said(field: &str, text: &str) -> bool {
    match field {
        NAME => !carries_a_login(text),
        HOST => is_a_host(text),
        _ => FOLDERS.contains(&field) && is_a_folder(text),
    }
}

/// Whether `text` is an address, or may have a login before a host.
fn carries_a_login(text: &str) -> bool {
    text.contains("://") || text.contains('@')
}

/// Whether `text` is the name or the address of a host, with a port at most.
fn is_a_host(text: &str) -> bool {
    let is_a_port = |port: &str| !port.is_empty() && port.bytes().all(|one| one.is_ascii_digit());
    let is_named = |name: &str| {
        !name.is_empty()
            && name
                .bytes()
                .all(|one| one.is_ascii_alphanumeric() || matches!(one, b'.' | b'-' | b'_'))
    };
    if text.parse::<Ipv6Addr>().is_ok() || is_named(text) {
        return true;
    }
    text.rsplit_once(':').is_some_and(|(host, port)| {
        let within = host
            .strip_prefix('[')
            .and_then(|host| host.strip_suffix(']'));
        is_a_port(port)
            && within.map_or_else(|| is_named(host), |host| host.parse::<Ipv6Addr>().is_ok())
    })
}

/// Whether `text` is a folder: from the root, no address, with no login and no key in it.
fn is_a_folder(text: &str) -> bool {
    text.starts_with('/')
        && !text.contains("//")
        && !text.contains(['@', '?', '#'])
        && path_keys(text).next().is_none()
}

/// Whether `name` may repeat one of `others`: it holds one, stands in one, or has as much in common
/// with one as a refusal may not say of a secret.
fn may_repeat(name: &str, others: &BTreeSet<String>) -> bool {
    let lower = name.to_ascii_lowercase();
    others.iter().any(|other| {
        other.contains(&lower) || (other.len() >= TELLING && lower.contains(other.as_str()))
    }) || repeats_any(name, others)
}

#[cfg(test)]
mod tests;
