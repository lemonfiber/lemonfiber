//! What setup asks for, and what an answer to it is.
//!
//! The vocabulary of the conversation: one type per question, so an answer that does
//! not make sense cannot be represented rather than being caught later.

use std::collections::BTreeMap;

use super::{PathBuf, Protocols};
use crate::alert::Appetite;
use crate::locale::Locale;
use crate::ports::service::IndexerProtocol;
use crate::zone::Zone;
use serde::{Deserialize, Serialize};

/// How the operator wants their existing and downloaded media served, where they
/// want it served at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Library {
    /// No media server; an existing player, or downloads only.
    None,
    /// The media server in a container — the portable default that works everywhere.
    #[serde(rename = "container", alias = "jellyfin-docker")]
    Docker,
    /// The media server on the host, for a hardware encoder the container cannot reach.
    ///
    /// Only a valid answer where the platform offers it; the wizard rejects it
    /// elsewhere rather than letting a surface record a choice that buys nothing.
    #[serde(rename = "host", alias = "jellyfin-native")]
    Native,
}

impl Library {
    /// The `MEDIA_SERVER_MODE` this choice records, where it runs a media server at all.
    ///
    /// `None` means no media server, which writes no mode rather than a third one.
    pub(crate) const fn mode(self) -> Option<&'static str> {
        match self {
            Self::Docker => Some("docker"),
            Self::Native => Some("native"),
            Self::None => None,
        }
    }

    /// The choice a recorded `MEDIA_SERVER_MODE` stands for — the inverse of
    /// `Self::mode` — or `None` for a value that is neither mode, so a later
    /// reader draws no conclusion from a setting it does not recognise.
    #[must_use]
    pub fn from_mode(mode: &str) -> Option<Self> {
        [Self::Docker, Self::Native]
            .into_iter()
            .find(|library| library.mode() == Some(mode))
    }
}

/// An indexer credential the operator supplied, and whether it was proven.
///
/// `validated` records that the live test accepted the key before this was kept, since
/// setup keeps no other. One an earlier version kept unproven carries it off, and the
/// credential inventory reports that one as kept without being proven.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Indexer {
    /// The indexer's API base URL.
    pub url: String,
    /// The API key it authenticates with.
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    pub key: String,
    /// Whether a live test proved the key before it was kept.
    ///
    /// Defaulted when it is absent, so a surface submitting an answer states only
    /// what was entered; what a test decided is not a caller's to assert.
    #[serde(default)]
    pub validated: bool,
}

impl std::fmt::Debug for Indexer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Indexer")
            .field("url", &self.url)
            .field("validated", &self.validated)
            .finish_non_exhaustive()
    }
}

/// Whether a VPN carries the torrent traffic, and where none does, that the
/// operator was told what that costs and chose to go on.
///
/// Two states rather than a bool, because the second is not merely "no". Torrents
/// expose the home address to every peer, so going without is a decision the
/// operator has to make knowingly — and one a later run must not quietly re-ask,
/// nor a diagnosis mistake for an oversight. Recording the acceptance is what
/// makes it theirs.
///
/// Read from what a progress file written before the egress guard's questions holds
/// too: the bare `"carrying"` reads as carrying with nothing given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case", from = "Given")]
#[schemars(with = "Given", rename = "SetupVpn")]
pub enum Vpn {
    /// A VPN carries it, through the egress guard set up with what was given.
    Carrying(Guarded),
    /// Nothing does, and the operator confirmed they understood that.
    Absent,
}

/// The egress guard's settings and secrets, as setup's VPN step was answered with them.
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "SetupGuarded")]
pub struct Guarded {
    /// Each of its settings given, by name, with its value.
    #[serde(default)]
    pub settings: BTreeMap<String, String>,
    /// Each of its secrets given, by the name the secret store holds it under, with its
    /// value.
    #[serde(default)]
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    pub secrets: BTreeMap<String, String>,
}

impl std::fmt::Debug for Guarded {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Guarded")
            .field("settings", &self.settings)
            .field("secrets", &self.secrets.keys().collect::<Vec<_>>())
            .finish()
    }
}

/// A VPN answer as it is read: carrying with the guard's settings and secrets, or either
/// word alone.
#[derive(Deserialize, schemars::JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "SetupVpnGiven")]
enum Given {
    /// Carrying, with what was given.
    Given(Carried),
    /// Carrying with nothing given, or nothing carrying it.
    Said(Said),
}

/// Carrying, with what was given.
#[derive(Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
#[schemars(rename = "SetupVpnCarrying")]
enum Carried {
    /// A VPN carries it, through the egress guard set up with what was given.
    Carrying(Guarded),
}

/// Either answer, in a word.
#[derive(Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "SetupVpnSaid")]
enum Said {
    /// A VPN carries it, with nothing given for the egress guard.
    Carrying,
    /// Nothing does, and the operator confirmed they understood that.
    Absent,
}

impl From<Given> for Vpn {
    fn from(given: Given) -> Self {
        match given {
            Given::Given(Carried::Carrying(guarded)) => Self::Carrying(guarded),
            Given::Said(Said::Carrying) => Self::Carrying(Guarded::default()),
            Given::Said(Said::Absent) => Self::Absent,
        }
    }
}

/// Where the credentials step stands: not yet reached, reached and left empty, or
/// answered with an indexer.
///
/// A three-state value of its own rather than a nested option, so the "answered
/// but empty" case survives being written and read back — a plain
/// `Option<Option<_>>` collapses it to the same `null` as "not answered", and a
/// resumed run would ask the skipped step again.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Credentials {
    /// The step has not been reached yet.
    #[default]
    Unanswered,
    /// Reached, and left without an indexer — a supported end, not a gap.
    Empty,
    /// Answered with an indexer, proven or not.
    Given(Indexer),
}

/// The user and group the containers run as, as the operator answered it.
///
/// A three-state value of its own for the reason [`Credentials`] is one: "answered,
/// keeping the image's own" has to survive being written and read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContainerUser {
    /// The step has not been reached yet.
    #[default]
    Unanswered,
    /// Reached, and left to the image's own user and group.
    Kept,
    /// Answered with a user and a group.
    Set(u32, u32),
}

impl ContainerUser {
    /// Why the services do not run as `given`, and what to give instead, where it is root's.
    #[must_use]
    pub fn refused(given: (u32, u32)) -> Option<(String, String)> {
        super::is_root(given).then(super::not_as_root)
    }
}

impl From<Option<(u32, u32)>> for ContainerUser {
    fn from(given: Option<(u32, u32)>) -> Self {
        given.map_or(Self::Kept, |(user, group)| Self::Set(user, group))
    }
}

/// A Usenet provider login the operator supplied, and whether it was proven.
///
/// Its password rides here the way the stack holds its other secrets; `validated`
/// records that the live login took before it was kept, since setup keeps no other.
/// One an earlier version kept unproven carries it off, and the credential inventory
/// reports that one as kept without being proven.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Provider {
    /// The provider's hostname.
    pub host: String,
    /// The port it answers NNTP on.
    pub port: u16,
    /// The account username.
    pub user: String,
    /// The account password.
    #[schemars(transform = lemonfiber_error::withheld::secret)]
    pub pass: String,
    /// Whether to connect over TLS, as it must be to carry the password.
    pub tls: bool,
    /// Whether a live login proved the account before it was kept.
    ///
    /// Defaulted when it is absent, for the same reason the indexer's is.
    #[serde(default)]
    pub validated: bool,
}

impl std::fmt::Debug for Provider {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Provider")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("user", &self.user)
            .field("tls", &self.tls)
            .field("validated", &self.validated)
            .finish_non_exhaustive()
    }
}

/// Where the Usenet-provider step stands: the same three states the credentials
/// step has, kept distinct on the wire for the same reason.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Usenet {
    /// The step has not been reached yet.
    #[default]
    Unanswered,
    /// Reached, and left without a provider — a supported end.
    Empty,
    /// Answered with a provider, proven or not.
    Given(Provider),
}

/// What the operator has answered so far.
///
/// Every field is optional because a wizard mid-flight is partly answered, and a
/// resumed one is restored to exactly that partial state. This is also the review
/// payload: the complete set of values that will be written, shown before any of
/// them is.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Answers {
    /// Which download protocols the operator wants.
    pub protocols: Option<Protocols>,
    /// Where downloads and the library live.
    pub data_location: Option<PathBuf>,
    /// The indexer credential, where a download protocol was chosen. Its own
    /// three-state value so "answered, none given" survives a resume, which a
    /// nested option would lose. Absent from an older progress file, so defaulted.
    #[serde(default)]
    pub credentials: Credentials,
    /// The Usenet provider, where Usenet was chosen. Its own three-state value for
    /// the same reason the indexer's is. Absent from an older progress file, so
    /// defaulted.
    #[serde(default)]
    pub usenet: Usenet,
    /// Whether the indexer serves Usenet or torrents, where both were chosen and an
    /// indexer given. Absent from an older progress file, so defaulted.
    #[serde(default)]
    pub indexer_protocol: Option<IndexerProtocol>,
    /// The container user and group, where the platform makes it meaningful. Its own
    /// three-state value for the reason the indexer's is. Absent from an older progress
    /// file, so defaulted.
    #[serde(default)]
    pub service_user: ContainerUser,
    /// How the library is served.
    pub library: Option<Library>,
    /// Whether the household beyond the operator will use it.
    pub household: Option<bool>,
    /// How much the operator wants to be told about. Absent from a progress file
    /// written before the question existed, so defaulted rather than failing the
    /// resume.
    #[serde(default)]
    pub notifications: Option<Appetite>,
    /// Whether a VPN carries the torrents, where torrents were chosen. Absent from
    /// a progress file written before the question existed, so defaulted rather
    /// than failing the resume.
    #[serde(default)]
    pub vpn: Option<Vpn>,
    /// Whether the stack starts on boot.
    pub autostart: Option<bool>,
    /// The house's zone and locale, where the operator confirmed or gave them. Absent
    /// from a progress file written before the question existed, so defaulted.
    #[serde(default)]
    pub house: Option<House>,
}

/// Where the house is: the zone the stack runs in and the house's language and region.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "SetupHouse")]
pub struct House {
    /// The zone the stack runs in, which it writes as `TZ`.
    pub zone: Zone,
    /// The house's language and region.
    pub locale: Locale,
}

/// One answer, tagged by the step it belongs to.
///
/// Read back as well as built, because a surface that is not in this process
/// submits one: the tag is the step, so an answer names the question it belongs
/// to rather than arriving as a field a reader has to guess the meaning of.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Answer {
    /// The house's zone and locale, as the operator confirmed or gave them.
    House(House),
    /// The protocol choice.
    Protocols(Protocols),
    /// Whether a VPN carries the torrents, and where none does, that the operator
    /// accepted what that means.
    Vpn(Vpn),
    /// The data location.
    DataLocation(PathBuf),
    /// The indexer credential the operator settled on, or none where they entered
    /// nothing.
    Credentials(Option<Indexer>),
    /// Whether the indexer serves Usenet or torrents.
    IndexerProtocol(IndexerProtocol),
    /// The Usenet provider the operator settled on, or none where they entered
    /// nothing.
    Provider(Option<Provider>),
    /// The container user and group, or none where it is not needed.
    ServiceUser(Option<(u32, u32)>),
    /// How the library is served.
    Library(Library),
    /// How much the operator wants to be told about.
    Notifications(Appetite),
    /// Whether the household uses it.
    Household(bool),
    /// Whether to start on boot.
    Autostart(bool),
}

/// Why an answer could not be accepted.
///
/// Not every value a surface could submit is meaningful on every platform, and
/// the wizard rejects the ones that are not rather than recording a choice that
/// would silently do nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejected {
    /// A native media server was chosen where the platform cannot reach a hardware
    /// encoder, so the choice would buy nothing.
    NativeMediaServerUnavailable,
    /// A container user was given where ownership is mapped away, so it would have
    /// no observable effect.
    ServiceUserNotApplicable,
    /// Root was given as the user or the group the services run as.
    ServiceUserIsRoot,
}
