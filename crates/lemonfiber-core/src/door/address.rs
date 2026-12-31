//! The address the household is handed, and what that address is worth.
//!
//! Two kinds of address, and the difference between them is what a bookmark is
//! worth six months later. A name this machine answers to survives the router
//! handing out a different lease; the number the router handed out does not, and a
//! household member whose bookmark has quietly stopped working does not debug it —
//! they ask the operator, or they stop using the thing.
//!
//! So the name is preferred wherever there is one to prefer, the operator's own
//! recorded address is used where there is not, and where there is neither there is
//! no address rather than a guess. An address invented from a default is one
//! somebody sends on, and the whole of this feature is that what gets sent on is
//! true.
//!
//! Nothing here is remembered. The address is built from what the machine says
//! about itself at the moment of asking, so one that has been renamed or moved
//! answers as it is now rather than as it was when something last looked.

use std::net::IpAddr;

use lemonfiber_manifest::container::answering::at_port;
use serde::Serialize;

use crate::platform::Environment;

/// The suffix a machine's own name is reached under on the local network.
const LOCAL: &str = ".local";

/// The recorded address that means this machine and nowhere else.
pub const ONLY_HERE: &str = "localhost";

/// What is said about an address that was written down as a number.
const MAY_CHANGE: &str = "That address is a number, and routers hand out different ones — so it \
                          can stop working without anything here having changed.";

/// Where the front door is reached, and what is worth knowing about the address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Address {
    /// The whole address, as it would be typed or followed.
    pub url: String,
    /// What is worth knowing about the address itself, where anything is. Absent
    /// for one that keeps working on its own.
    pub caution: Option<String>,
}

/// Whether this machine answers to its own name on the local network without
/// anything having been installed for it.
///
/// macOS and Windows each ship a responder and answer to `name.local` out of a
/// clean install. On Linux the responder is a separate package that many hosts do
/// not run, so a name offered there is one that may resolve nowhere — which is a
/// worse address than a number, because it fails without looking wrong.
#[must_use]
pub const fn publishes_a_name(environment: Environment) -> bool {
    match environment {
        Environment::MacOs | Environment::Windows => true,
        Environment::LinuxNative | Environment::LinuxDesktop | Environment::Unsupported => false,
    }
}

/// Whether a recorded address is one another device could reach.
///
/// The default this stack ships is this machine and nowhere else, which is the
/// right default for a machine nobody has told where it is and the wrong address to
/// hand anybody. An address that is not a number is taken at its word: a name the
/// operator wrote down is one their network resolves, which is not something this
/// can check and not something it should overrule.
#[must_use]
pub(crate) fn reaches_the_household(recorded: &str) -> bool {
    let written = recorded.trim();
    if written.is_empty() {
        return false;
    }
    written.parse::<IpAddr>().map_or_else(
        |_| !written.eq_ignore_ascii_case(ONLY_HERE),
        |address| !(address.is_loopback() || address.is_unspecified()),
    )
}

/// The host of the address the household is handed for this machine, and whether it is the
/// machine's own name: that name where it answers to it, and otherwise the address recorded,
/// where another device could reach it.
fn host(
    name: Option<&str>,
    recorded: Option<&str>,
    environment: Environment,
) -> Option<(String, bool)> {
    name.map(str::trim)
        .filter(|name| publishes_a_name(environment) && !name.is_empty())
        .map(|name| (reachable(name), true))
        .or_else(|| Some((household_host(recorded)?.to_owned(), false)))
}

/// The address `recorded`, where another device could reach it.
fn household_host(recorded: Option<&str>) -> Option<&str> {
    recorded
        .map(str::trim)
        .filter(|recorded| reaches_the_household(recorded))
}

/// Every address the household reaches a service at, on this machine's `port` and under
/// `label` in front of the domain recorded, as a request names it: this machine itself, the
/// host of the address handed out, the address recorded, and the name under the domain where
/// a network resolves one.
#[must_use]
pub(crate) fn reached_at(label: Option<&str>, port: u16, place: &Place<'_>) -> Vec<String> {
    let handed = host(place.named, place.recorded, place.environment).map(|(host, _)| host);
    std::iter::once(ONLY_HERE.to_owned())
        .chain(handed)
        .chain(household_host(place.recorded).map(str::to_owned))
        .map(|host| at_port(&host, port))
        .chain(
            label
                .zip(named_domain(place.domain))
                .map(|(label, domain)| format!("{label}.{domain}")),
        )
        .collect()
}

/// The host this machine is reached at by the name `name` it calls itself, as a browser asks
/// for it; nothing where it does not answer to its name.
#[must_use]
pub(crate) fn called(name: &str, environment: Environment) -> Option<String> {
    let (host, _) = host(Some(name), None, environment)?;
    Some(host.to_ascii_lowercase())
}

/// What is said of an address a service was not told it is reached at.
const NEW_NAME: &str = "This machine has a new name. Run `lemonfiber up` once, or this link is \
                        refused.";

impl Address {
    /// This address, saying so where it is one of `untold`, each as a request names it.
    pub(crate) fn told_beside(self, untold: &[String]) -> Self {
        let refused = self
            .url
            .strip_prefix("http://")
            .is_some_and(|at| untold.iter().any(|one| one.eq_ignore_ascii_case(at)));
        Self {
            caution: if refused {
                Some(NEW_NAME.to_owned())
            } else {
                self.caution
            },
            ..self
        }
    }
}

/// The address to hand the household for a service on this machine's `port`.
///
/// `name` is what the machine calls itself and `recorded` is what the operator
/// wrote down as the address their household links point at. Nothing where neither
/// answers.
#[must_use]
pub fn address(
    name: Option<&str>,
    recorded: Option<&str>,
    environment: Environment,
    port: u16,
) -> Option<Address> {
    let (host, named) = host(name, recorded, environment)?;
    Some(Address {
        url: format!("http://{}", at_port(&host, port)),
        caution: (!named && host.parse::<IpAddr>().is_ok()).then(|| MAY_CHANGE.to_owned()),
    })
}

/// The names a domain is never a real one under: kept for documentation and testing,
/// or meaning this machine alone, so none of them is somewhere another device arrives.
const RESERVED: [&str; 4] = ["example", "test", "invalid", "localhost"];

/// Where this machine is, as everything handing the household an address reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place<'a> {
    /// What the machine calls itself, where it says.
    pub named: Option<&'a str>,
    /// The address the operator recorded for the household's links, where they did.
    pub recorded: Option<&'a str>,
    /// The domain the stack's proxy publishes the household's services under, where
    /// one is configured.
    pub domain: Option<&'a str>,
    /// The platform, which decides whether the machine's own name can be offered.
    pub environment: Environment,
}

/// The address the household is handed for a service the stack's proxy publishes at
/// `label` — `https://<label>.<domain>`, the way the proxy's own route names it.
///
/// Nothing where no domain is configured, or where the one configured is a name kept
/// for examples and tests rather than one a network resolves: the proxy then serves on
/// a name nothing outside this machine is promised to answer, and an address built on
/// it is one somebody sends on and nobody arrives at.
#[must_use]
pub fn proxied(label: &str, domain: Option<&str>) -> Option<Address> {
    let domain = named_domain(domain)?;
    Some(Address {
        url: format!("https://{label}.{domain}"),
        caution: None,
    })
}

/// `domain`, without a trailing dot, where it is one a network could resolve: what the
/// household's names are under, and what the proxy publishes its own ports for.
#[must_use]
pub fn named_domain(domain: Option<&str>) -> Option<&str> {
    domain
        .map(|domain| domain.trim().trim_end_matches('.'))
        .filter(|domain| published(domain))
}

/// The address the household is handed for a service the stack's proxy alone publishes,
/// at `label` and at the `port` the proxy publishes for it on the household network: by
/// name where a domain a network resolves is configured, and otherwise at this machine
/// on that port, as for any service this machine publishes.
#[must_use]
pub fn through_proxy(label: &str, port: Option<u16>, place: &Place<'_>) -> Option<Address> {
    proxied(label, place.domain)
        .or_else(|| address(place.named, place.recorded, place.environment, port?))
}

/// Whether `domain` is one a network could resolve: not empty, and not under a name
/// kept for examples, tests or this machine alone.
fn published(domain: &str) -> bool {
    let last = domain.rsplit('.').next().unwrap_or_default();
    !domain.is_empty() && !RESERVED.iter().any(|kept| last.eq_ignore_ascii_case(kept))
}

/// A machine's name as another device on the network asks for it.
///
/// Always the `.local` form, because this is only reached where a responder answers
/// to it — that is what [`publishes_a_name`] establishes, and it is the one name
/// this can promise resolves.
///
/// **A domain already on the name is dropped rather than kept.** What the machine
/// reports about itself carries whatever suffix the router handed out with the
/// lease, and a router that hands out a domain does not necessarily answer for it:
/// `hostname` on a Mac behind a common home router reads
/// `machine.fritz.box`, which resolves nowhere, while `machine.local` answers. A
/// name that fails is worse than a number, because it fails without looking wrong.
///
/// An operator whose network really does resolve a qualified name is not losing it
/// — they write it down, and [`address`] takes a recorded name at its word.
fn reachable(name: &str) -> String {
    if name.ends_with(LOCAL) {
        return name.to_owned();
    }
    let itself = name.split_once('.').map_or(name, |(before, _)| before);
    format!("{itself}{LOCAL}")
}

#[cfg(test)]
mod tests;
