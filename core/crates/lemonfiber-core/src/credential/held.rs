//! Which credentials this stack holds, and who authenticates with each.
//!
//! Declared rather than discovered, for the reason the settings list is declared: an
//! inventory built by looking at what happens to be recorded answers about the file
//! rather than about the stack, and the credential worth knowing about is the one
//! that ought to be there and is not.
//!
//! **The consumer list is the load-bearing column.** Rotation walks it, and anything
//! left off it is something a rotation strands without saying so. The Usenet provider's
//! password is a case of it: the obvious consumer is the Usenet client, but lemonfiber's
//! own provider check reads the same password. A list naming services rather than
//! consumers would have one entry there and would leave the check reading a password
//! the provider no longer takes.

use lemonfiber_manifest::ApiKind;
use serde::Serialize;

use super::rotation::{Propagation, Reach};
use crate::config;

/// One thing that authenticates with a credential, and how a replacement gets to it.
///
/// The second half is what makes the consumer list act rather than merely inform. A
/// rotation reports one of these per consumer, derived from here, so a consumer added
/// to a credential appears in the next rotation's report without anybody having to
/// remember a second list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Consumer {
    /// What it is, as the operator would recognise it.
    pub name: &'static str,
    /// How a replacement gets to it.
    pub reached: Reached,
}

impl Consumer {
    /// One consumer at the service the credential is set on.
    const fn at_the_service(name: &'static str) -> Self {
        Self {
            name,
            reached: Reached::AtTheService,
        }
    }

    /// One consumer that reads the value out of its container's environment.
    const fn from_its_environment(name: &'static str, restart: &'static str) -> Self {
        Self {
            name,
            reached: Reached::FromItsEnvironment { restart },
        }
    }

    /// One consumer lemonfiber hands the credential to over its contract, by the command
    /// `set_by`, which reports what that consumer took.
    const fn handed_over(name: &'static str, set_by: &'static str) -> Self {
        Self {
            name,
            reached: Reached::HandedOver { set_by },
        }
    }

    /// One consumer that is lemonfiber itself, reading what it recorded.
    const fn read_by_lemonfiber(name: &'static str) -> Self {
        Self {
            name,
            reached: Reached::WhenLemonfiberReadsIt,
        }
    }

    /// How far a landed replacement has reached this consumer.
    #[must_use]
    pub fn reached(&self) -> Propagation {
        Propagation {
            consumer: self.name.to_owned(),
            reach: self.reached.reach(),
        }
    }
}

/// How a replacement gets to one consumer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reached {
    /// It is the service the credential is set on, so setting it is reaching it.
    AtTheService,
    /// It reads the value out of its own container's environment, which Compose
    /// fixed when that container was created. Recording a replacement is half of
    /// reaching it; the container has to be made again for the other half.
    FromItsEnvironment {
        /// The command that makes the container again.
        restart: &'static str,
    },
    /// It is lemonfiber, reading back what it recorded each time it needs it — so a
    /// recorded replacement is one it already has.
    WhenLemonfiberReadsIt,
    /// lemonfiber hands it the replacement over its contract, and it holds it only once
    /// it has read it back: the command that does so says, consumer by consumer, what
    /// each took, and nothing read off this list may say it on its behalf.
    HandedOver {
        /// The command that hands it over.
        set_by: &'static str,
    },
}

impl Reached {
    /// How far a landed replacement has reached a consumer reached this way.
    #[must_use]
    pub fn reach(self) -> Reach {
        match self {
            Self::AtTheService | Self::WhenLemonfiberReadsIt => Reach::Updated,
            Self::FromItsEnvironment { restart } => Reach::Pending {
                detail: restart.to_owned(),
            },
            Self::HandedOver { set_by } => Reach::Pending {
                detail: set_by.to_owned(),
            },
        }
    }
}

/// Who produced a credential, which decides what can be done about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    /// The operator supplied it, from an account they hold somewhere else.
    Operator,
    /// The service minted it for itself and wrote it into its own configuration.
    Service,
    /// lemonfiber minted it, because the service offers nothing durable to read.
    Lemonfiber,
}

impl Origin {
    /// How the origin is written on a surface.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Operator => "supplied by you",
            Self::Service => "generated by the service",
            Self::Lemonfiber => "generated by lemonfiber",
        }
    }

    /// Whether lemonfiber can produce a replacement for one of these itself.
    ///
    /// It can where it minted the value in the first place. Where the operator's
    /// provider issued it, a replacement is theirs to obtain — inventing one would
    /// produce a credential no service has ever heard of.
    #[must_use]
    pub const fn mints_its_own(self) -> bool {
        matches!(self, Self::Lemonfiber)
    }
}

/// What has to be running for a credential to be one this stack needs.
///
/// A stack whose torrents no VPN carries needs no VPN key, and reporting one absent
/// there would be reporting a gap nobody has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needed {
    /// Needed whatever this stack runs.
    Always,
    /// Needed only where a VPN carries this stack's torrents.
    ThroughVpn,
    /// Needed only where this stack downloads over Usenet.
    OverUsenet,
}

impl Needed {
    /// Whether what this stack runs makes the credential one it needs.
    #[must_use]
    pub const fn by(self, supported: config::Supported) -> bool {
        match self {
            Self::Always => true,
            Self::ThroughVpn => supported.tunnelled(),
            Self::OverUsenet => supported.protocols.usenet,
        }
    }
}

/// One credential this product knows about before it looks at anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// What it is, in the operator's words.
    pub name: &'static str,
    /// The setting it is recorded under.
    pub setting: &'static str,
    /// Everything that authenticates with it, and how a replacement gets to each.
    pub consumers: &'static [Consumer],
    /// Who produced it.
    pub origin: Origin,
    /// What has to be running for it to be needed.
    pub needed: Needed,
    /// The setting that records whether this credential was proven before it was
    /// kept, where anything records that.
    ///
    /// Present only for the two the operator supplies at setup, where proceeding
    /// without proof is a choice they are offered and one worth reporting back. A
    /// credential lemonfiber minted was set on its service and confirmed there
    /// before it was ever written down, so there is nothing separate to record.
    pub proven_by: Option<&'static str>,
}

/// Every consumer of the credential recorded under `setting` that is lemonfiber reading
/// what it recorded, each holding a replacement once it is recorded.
#[must_use]
pub fn read_by_lemonfiber(setting: &str) -> Vec<Propagation> {
    CATALOGUE
        .iter()
        .filter(|entry| entry.setting == setting)
        .flat_map(|entry| entry.consumers)
        .filter(|consumer| consumer.reached == Reached::WhenLemonfiberReadsIt)
        .map(Consumer::reached)
        .collect()
}

/// The setting the tunnel's private key is recorded under.
///
/// Named here rather than in the settings module because nothing in this product
/// reads it — the tunnel does, out of its own environment. What lemonfiber has to
/// know is that it exists, so an operator asking what secrets are held is told about
/// the one with the most to lose.
pub const VPN_PRIVATE_KEY: &str = "WIREGUARD_PRIVATE_KEY";

/// The tunnel's private key.
const VPN: Entry = Entry {
    name: "VPN private key",
    setting: VPN_PRIVATE_KEY,
    consumers: &[Consumer::from_its_environment(
        "the egress guard, the tunnel every torrent leaves through",
        "lemonfiber restart torrent",
    )],
    origin: Origin::Operator,
    needed: Needed::ThroughVpn,
    proven_by: None,
};

/// The Usenet account's password.
const USENET: Entry = Entry {
    name: "Usenet provider password",
    setting: config::PROVIDER_PASS_KEY,
    consumers: &[
        Consumer::handed_over(
            "the Usenet client, which downloads through the account",
            "lemonfiber config set USENET_PASS",
        ),
        Consumer::read_by_lemonfiber(
            "lemonfiber's own provider check, which reads what the account has left",
        ),
    ],
    origin: Origin::Operator,
    needed: Needed::OverUsenet,
    proven_by: Some(config::PROVIDER_VALIDATED_KEY),
};

/// The indexer's API key.
const INDEXER: Entry = Entry {
    name: "Indexer API key",
    setting: config::INDEXER_APIKEY_KEY,
    consumers: &[
        Consumer::handed_over(
            "the indexer aggregator, which searches the indexer on the stack's behalf",
            "lemonfiber config set INDEXER_APIKEY",
        ),
        Consumer::read_by_lemonfiber(
            "lemonfiber's own indexer check, which proves the indexer still answers",
        ),
    ],
    origin: Origin::Operator,
    needed: Needed::Always,
    proven_by: Some(config::INDEXER_VALIDATED_KEY),
};

/// What the media server's administrator password is called in front of an operator.
pub(crate) const MEDIA_SERVER_ADMIN_PASSWORD_NAME: &str = "Media server administrator password";

/// The media server's administrator password.
const MEDIA_SERVER: Entry = Entry {
    name: MEDIA_SERVER_ADMIN_PASSWORD_NAME,
    setting: config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY,
    consumers: &[Consumer::at_the_service(
        "the media server's own administrator account",
    )],
    origin: Origin::Lemonfiber,
    needed: Needed::Always,
    proven_by: None,
};

/// An account lemonfiber set up on one of the stack's own services: the name it signs in
/// under, and what the setting the password lemonfiber minted for it is recorded under
/// ends in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Account {
    /// The name it signs in under.
    pub(crate) username: &'static str,
    /// What the setting its password is recorded under ends in.
    pub(crate) holds: &'static str,
}

/// Whether `value` is the name of an account lemonfiber sets up on one of the stack's own
/// services.
#[must_use]
pub(crate) fn names_an_account(value: &str) -> bool {
    ApiKind::ALL
        .into_iter()
        .filter_map(account)
        .any(|account| account.username == value)
}

/// The account lemonfiber sets up on the stack's own service answering in `kind`, where
/// it sets one up.
#[must_use]
pub(crate) const fn account(kind: ApiKind) -> Option<Account> {
    let (username, holds) = match kind {
        ApiKind::Qbittorrent => (config::TORRENT_USER, config::PASSWORD_SUFFIX),
        ApiKind::Jellyfin => (
            config::MEDIA_SERVER_ADMIN_USER,
            config::ADMIN_PASSWORD_SUFFIX,
        ),
        ApiKind::Audiobookshelf => (config::LISTENING_SERVER_USER, config::PASSWORD_SUFFIX),
        ApiKind::Nzbhydra2 => (
            config::USENET_AGGREGATOR_ADMIN_USER,
            config::ADMIN_PASSWORD_SUFFIX,
        ),
        _ => return None,
    };
    Some(Account { username, holds })
}

/// Every credential named ahead of looking at the stack.
///
/// The keys the services mint for themselves are not here: which of them exist is a
/// question about what this stack runs, and the answer comes from the manifest.
pub const CATALOGUE: &[Entry] = &[VPN, USENET, INDEXER, MEDIA_SERVER];

/// The credentials this stack needs, given what it runs.
#[must_use]
pub fn catalogue(supported: impl Into<config::Supported>) -> Vec<Entry> {
    let supported = supported.into();
    CATALOGUE
        .iter()
        .filter(|entry| entry.needed.by(supported))
        .copied()
        .collect()
}

#[cfg(test)]
mod tests;
