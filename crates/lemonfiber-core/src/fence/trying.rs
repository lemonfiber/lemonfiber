//! Trying a VPN login in the guard's own image, before it is kept: how the program the guard's
//! container starts with is asked, and what its one line says.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::ports::program::Handed;

/// The argument the fence's program tries a login under.
const TRY: &str = "try";

/// What separates what is watched for from the guard's own start.
const THEN: &str = "--";

/// What is named in place of the addresses where nobody is to be asked.
const NOBODY: &str = "-";

/// How long a login is given to open its tunnel: long enough for `OpenVPN`, which gives a server
/// that does not answer 60 seconds, to be started again at another one.
pub(crate) const OPENS_WITHIN: Duration = Duration::from_secs(120);

/// What `OpenVPN` writes where the provider refused the login. `WireGuard` writes nothing:
/// it answers no key it does not know.
const REFUSAL: &str = "AUTH_FAILED";

/// What a try came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CameTo {
    /// The tunnel opened and carried something back, and comes out at this address where one was
    /// asked and answered.
    Taken(Option<String>),
    /// The provider refused the login.
    Refused,
    /// Nothing came through a tunnel in time, for this reason.
    Silent(String),
}

/// What the program is given to try a login with, asking each of `addresses` where the tunnel
/// comes out, or nobody where there are none, ahead of `start`, the guard's own.
pub(crate) fn arguments(addresses: &[String], start: &[String]) -> Vec<String> {
    [TRY.to_owned(), OPENS_WITHIN.as_secs().to_string()]
        .into_iter()
        .chain(std::iter::once(REFUSAL.to_owned()))
        .chain(addresses.iter().cloned())
        .chain(addresses.is_empty().then(|| NOBODY.to_owned()))
        .chain(std::iter::once(THEN.to_owned()))
        .chain(start.iter().cloned())
        .collect()
}

/// `settings` as the program reads them from its standard input.
pub(crate) fn handed(settings: &BTreeMap<String, String>) -> Handed {
    Handed::of(
        settings
            .iter()
            .flat_map(|(name, value)| format!("{name}={value}\0").into_bytes())
            .collect(),
    )
}

/// What the line `said` says, or nothing where it is none of the program's.
pub(crate) fn read(said: &str) -> Option<CameTo> {
    let said = said.trim();
    if let Some(why) = said.strip_prefix("silent: ") {
        return Some(CameTo::Silent(why.to_owned()));
    }
    match said.split_once(' ') {
        None if said == "taken" => Some(CameTo::Taken(None)),
        None if said == "refused" => Some(CameTo::Refused),
        Some(("taken", address)) if address.parse::<std::net::IpAddr>().is_ok() => {
            Some(CameTo::Taken(Some(address.to_owned())))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
