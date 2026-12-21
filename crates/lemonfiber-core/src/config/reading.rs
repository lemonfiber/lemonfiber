//! Reading a recorded value back out of the operator's own file.
//!
//! What each setting is *called* is declared next door, beside the list a writer
//! is held to. This is the other half: what a written value comes to, which is a
//! question with its own answers — a blank is a mistake and never an intent, and a
//! hand-added quote is not part of the value.
//!
//! Apart because they outgrew one file together, and they are two questions: the
//! one above is what may be written, and this is what it means once it is.

use std::path::PathBuf;

use super::env;
use super::reaching::offline;
use super::Indexer;
use super::{
    DATA_ROOT_KEY, DEFAULT_IP_ECHO, DOMAIN_KEY, EXPOSED_KEY, FRONT_DOOR_KEY, HOUSEHOLD_HOST_KEY,
    INDEXER_APIKEY_KEY, INDEXER_URL_KEY, IP_ECHO_KEY, PGID_KEY, PROVIDER_HOST_KEY,
    PROVIDER_PASS_KEY, PROVIDER_PORT_KEY, PROVIDER_TLS_KEY, PROVIDER_USER_KEY, PUID_KEY,
    SECOND_IP_ECHO, UNMANAGED_KEY, VPN_KEY, VPN_PORT_FORWARDING_KEY, VPN_PROVIDER_KEY,
};
use crate::ports::service::ProviderLogin;

pub(crate) use lemonfiber_words::setting::{bare, reads_as_off, reads_as_on, unquoted};

/// Whether the operator chose torrents without a VPN: only a written off says so, and a
/// blank or absent setting leaves a VPN carrying them.
#[must_use]
pub fn vpn_declined_from_env(file: &env::EnvFile) -> bool {
    file.get(VPN_KEY)
        .is_some_and(|value| !unquoted(value).is_empty() && reads_as_off(value))
}

/// The IP-echo service to verify egress against, or `None` where the operator
/// has switched leak detection off.
///
/// Absent or affirmative leaves the default in place; an explicit off disables
/// it, at the stated cost of losing leak detection; any other value replaces the
/// default with the operator's own endpoint — so the one third-party dependency
/// the check has is replaceable as well as disableable.
///
/// The blanket switch is read here rather than beside the other four, because this
/// setting names a source as well as answering yes or no: a source named under
/// `offline` is a source nothing may ask.
#[must_use]
pub fn ip_echo_from_env(file: &env::EnvFile) -> Vec<String> {
    let defaults = || vec![DEFAULT_IP_ECHO.to_owned(), SECOND_IP_ECHO.to_owned()];
    if offline(file) {
        return Vec::new();
    }
    match file.get(IP_ECHO_KEY) {
        None => defaults(),
        Some(value) if reads_as_on(value) => defaults(),
        Some(value) if reads_as_off(value) => Vec::new(),
        // Several, comma-separated, so an operator who wants their own sources can
        // still have more than one — the point of asking two is lost if naming one
        // silently drops back to trusting a single stranger.
        Some(value) => unquoted(value)
            .split(',')
            .map(str::trim)
            .filter(|source| !source.is_empty())
            .map(str::to_owned)
            .collect(),
    }
}

/// The Usenet provider's hostname, where one is recorded.
///
/// Blank is absent rather than a provider named the empty string, the way every
/// half-written setting here is read.
#[must_use]
pub fn provider_host_from_env(file: &env::EnvFile) -> Option<String> {
    file.get(PROVIDER_HOST_KEY)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// The Usenet login the operator gave, where the stack downloads over Usenet and every
/// half of it is recorded: a blank half, or a port that is not one, is no login.
#[must_use]
pub fn provider_login_from_env(file: &env::EnvFile) -> Option<ProviderLogin> {
    if !super::Protocols::from_env(file).usenet {
        return None;
    }
    let half = |key: &str| {
        file.get(key)
            .map(str::trim)
            .filter(|value| !value.is_empty())
    };
    Some(ProviderLogin {
        host: half(PROVIDER_HOST_KEY)?.to_owned(),
        port: half(PROVIDER_PORT_KEY)?.parse().ok()?,
        tls: file.get(PROVIDER_TLS_KEY).is_some_and(reads_as_on),
        username: half(PROVIDER_USER_KEY)?.to_owned(),
        password: file
            .get(PROVIDER_PASS_KEY)
            .filter(|value| !value.trim().is_empty())?
            .to_owned(),
    })
}

/// The hours the operator does not want waking for, where they have said.
///
/// Both halves come from the same file the stack reads, so the window and the zone it is
/// read in cannot disagree with what the containers were handed.
#[must_use]
pub fn quiet_from_env(file: &env::EnvFile) -> Option<crate::alert::Quiet> {
    let said = file.get(super::QUIET_HOURS_KEY)?;
    let zone = file
        .get(super::ZONE_KEY)
        .map(str::trim)
        .filter(|zone| !zone.is_empty())
        .unwrap_or(super::DEFAULT_ZONE);
    crate::alert::Quiet::parse(said, zone)
}

/// The Compose project lemonfiber manages.
///
/// Its own unless a setup already on the machine was adopted, which is what makes
/// lemonfiber a control surface over somebody else's stack rather than a second stack
/// standing beside it. Blank reads as unset, the way every other recorded value does.
#[must_use]
pub fn project_from_env(file: &env::EnvFile) -> String {
    file.get(super::PROJECT_KEY)
        .map(str::trim)
        .filter(|named| !named.is_empty())
        .map_or_else(|| crate::PRODUCT.to_owned(), str::to_owned)
}

/// Where the operator chose to keep downloads and media, if they have chosen.
///
/// Absent until setup writes it, and an empty value is read as absent rather
/// than as the current directory — a data root of nothing is a mistake, never an
/// intent, and probing the working directory in its place would test the wrong
/// filesystem. Absent too where it names an NFS export, which is no path on this machine.
#[must_use]
pub fn data_root_from_env(file: &env::EnvFile) -> Option<PathBuf> {
    stored(file).and_then(|storage| storage.on_this_machine().cloned())
}

/// The NFS export the operator keeps the data on, where `DATA_ROOT` names one that will
/// do.
#[must_use]
pub fn nfs_from_env(file: &env::EnvFile) -> Option<super::storage::Export> {
    stored(file).and_then(|storage| storage.export().cloned())
}

/// Why `DATA_ROOT` is refused, where it names an NFS export that will not do.
#[must_use]
pub fn data_root_refused(file: &env::EnvFile) -> Option<crate::error::Problem> {
    let written = file.get(DATA_ROOT_KEY)?;
    super::storage::Storage::read(written)
        .err()
        .map(|refused| refused.problem(written.trim()))
}

/// Where `DATA_ROOT` keeps the data, where it names somewhere that will do.
fn stored(file: &env::EnvFile) -> Option<super::storage::Storage> {
    super::storage::Storage::read(file.get(DATA_ROOT_KEY)?)
        .ok()
        .flatten()
}

/// The address the operator recorded for the household's links, if they have.
///
/// An empty value is read as absent rather than as an address of nothing, the same
/// reading the data root gets and for the same reason: a blank is a mistake, never
/// an intent.
#[must_use]
pub fn household_host_from_env(file: &env::EnvFile) -> Option<String> {
    file.get(HOUSEHOLD_HOST_KEY)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// The address the stack's services tell the core what happened at, where the operator
/// wrote one; a blank is read as absent.
#[must_use]
pub fn events_address_from_env(file: &env::EnvFile) -> Option<String> {
    file.get(super::EVENTS_ADDRESS_KEY)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// The domain the stack's proxy publishes the household's services under, where one
/// is written.
///
/// An empty value is read as absent, as the household address is. Whether it is one a
/// network resolves is the door's to decide, where an address is built on it.
#[must_use]
pub fn household_domain_from_env(file: &env::EnvFile) -> Option<String> {
    file.get(DOMAIN_KEY)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// The service the operator named as the front door, if they have named one.
///
/// An empty value is read as absent rather than as a service named nothing, the
/// same reading the household address gets and for the same reason: a blank is a
/// mistake, never an intent. Whether the name is one this stack may send a
/// household to is decided where the door is, not here — a setting that vetted
/// itself would be a second opinion about the household tier.
#[must_use]
pub fn front_door_from_env(file: &env::EnvFile) -> Option<String> {
    file.get(FRONT_DOOR_KEY)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// The indexer the operator configured, where both its URL and key are present.
///
/// Only a complete pair is an indexer to re-prove; a half-written one — a URL
/// with no key — is treated as none rather than a credential to test.
#[must_use]
pub fn indexer_from_env(file: &env::EnvFile) -> Option<Indexer> {
    let present = |key| {
        file.get(key)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    Some(Indexer {
        url: present(INDEXER_URL_KEY)?,
        key: present(INDEXER_APIKEY_KEY)?,
    })
}

/// The protocol the operator's indexer serves, where the stack downloads over one, or
/// downloads over both and `INDEXER_PROTOCOL` names one.
#[must_use]
pub fn indexer_protocol_from_env(
    file: &env::EnvFile,
) -> Option<crate::ports::service::IndexerProtocol> {
    super::Protocols::from_env(file).indexer_protocol(file.get(super::INDEXER_PROTOCOL_KEY))
}

/// The user and group the service containers run as, where both are configured.
///
/// Both or neither: deciding whether that user can write a directory needs the
/// pair, and one half without the other cannot answer the question, so a
/// half-configured file is treated as unconfigured rather than guessed at.
#[must_use]
pub fn service_user_from_env(file: &env::EnvFile) -> Option<(u32, u32)> {
    let uid = file.get(PUID_KEY)?.trim().parse().ok()?;
    let gid = file.get(PGID_KEY)?.trim().parse().ok()?;
    Some((uid, gid))
}

/// What the operator recorded about VPN port forwarding: whether they asked for
/// it, and which provider is meant to grant it.
///
/// Port forwarding is a per-provider capability — only some VPNs offer it — so
/// the provider name travels with the switch. The name is consulted not to decide
/// whether the tunnel works, but to name a provider's known trap when the switch
/// is on and no port arrives.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PortForward {
    /// Whether `VPN_PORT_FORWARDING` reads as switched on.
    pub enabled: bool,
    /// The provider name, lower-cased, where one is recorded.
    ///
    /// Carried even when the switch is off, but only read when it is on.
    pub provider: Option<String>,
}

/// What the operator recorded about port forwarding.
///
/// Absent or off leaves it disabled, in which case there is no forwarded port to
/// verify and the check does not apply. A blank provider is read as absent rather
/// than as a provider named the empty string.
#[must_use]
pub fn port_forward_from_env(file: &env::EnvFile) -> PortForward {
    PortForward {
        enabled: file.get(VPN_PORT_FORWARDING_KEY).is_some_and(reads_as_on),
        // `bare`, not a plain trim: the switch is de-quoted the same way, and a
        // provider left quoted would otherwise miss its known trap — the very
        // guidance the check exists to give — and read as an unknown provider.
        provider: file
            .get(VPN_PROVIDER_KEY)
            .map(bare)
            .filter(|value| !value.is_empty()),
    }
}

/// The fewest words that are a reason rather than a shrug.
///
/// The same floor the displayed-settings register is held to, for the same reason:
/// "yes" and "ok" record that somebody clicked past a warning, and a sentence
/// records what they knew when they did. Whoever reads this next is usually not the
/// person who wrote it.
const A_REASON: usize = 4;

/// The admin services deliberately exposed, each with why.
///
/// Pairs of `service=reason`, comma-separated. An entry naming no reason, or one too
/// short to be one, is **not** an acknowledgement and is dropped — so the exposure it
/// would have excused goes on being reported. Failing that way round is the point: a
/// malformed acknowledgement that silenced the warning would be the one arrangement
/// worse than no acknowledgement at all.
#[must_use]
pub fn exposed_from_env(file: &env::EnvFile) -> Vec<(String, String)> {
    file.get(EXPOSED_KEY)
        .unwrap_or_default()
        .split(',')
        .filter_map(|entry| entry.split_once('='))
        .map(|(service, why)| (service.trim().to_owned(), why.trim().to_owned()))
        .filter(|(service, why)| !service.is_empty() && why.split_whitespace().count() >= A_REASON)
        .collect()
}

/// The areas the operator declared unmanaged, each with why.
///
/// The same shape as the register above and a lower bar for the reason, for the reason
/// [`crate::unmanaged`] gives: these two fail in opposite directions, and a dropped
/// entry here is somebody who believes a file is theirs and is about to find out it is
/// not. Parsed where the rule about it lives rather than restated here, since a second
/// copy of "what makes an entry a declaration" is a second place for it to drift.
#[must_use]
pub fn unmanaged_from_env(file: &env::EnvFile) -> Vec<(String, String)> {
    crate::unmanaged::parse(file.get(UNMANAGED_KEY).unwrap_or_default())
}

#[cfg(test)]
mod tests;
