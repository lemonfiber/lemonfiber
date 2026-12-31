//! The gate the request service reaches the curators and the media server through: the
//! routes it admits, the credential it presents on each, and the tokens it admits there.

use async_trait::async_trait;

use super::Failure;
use crate::Instant;

/// What a route reaches.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum Target {
    /// A curator.
    Curator {
        /// The media type it files.
        media_type: String,
    },
    /// The media server, answered in Jellyfin's API and reached at its internal TLS port.
    MediaServer {
        /// The SHA-256 of each certificate that port may present, in lower-case
        /// hexadecimal: the only ones the gate accepts.
        pins: Vec<String>,
    },
    /// Emby as the media server, answered in its own API and reached at its internal TLS
    /// port.
    Emby {
        /// The SHA-256 of each certificate that port may present, in lower-case
        /// hexadecimal: the only ones the gate accepts.
        pins: Vec<String>,
    },
    /// Plex as the media server, answered in its own API at [`PLEX_PORT`] with no path
    /// segment, and reached at its internal TLS port.
    Plex {
        /// The SHA-256 of each certificate that port may present, in lower-case
        /// hexadecimal: the only ones the gate accepts.
        pins: Vec<String>,
        /// How the request service is linked to Plex, which says what the gate admits on
        /// the route and what it answers for plex.tv.
        link: PlexLink,
    },
}

/// The port the gate answers its Plex route on, inside the stack's network.
pub const PLEX_PORT: u16 = 32400;

/// How the request service is linked to Plex, as `PLEX_LINK_MODE` names it.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case", tag = "mode", deny_unknown_fields)]
pub enum PlexLink {
    /// Its owner is its own managed account, whose token is the one the route admits.
    Managed,
    /// Its owner is the operator's own Plex account, signed in on its own page.
    Owner {
        /// The plex.tv account id of the account that claimed Plex: the gate admits a
        /// token plex.tv answers as it.
        account: String,
    },
    /// Its owner is its own managed account, holding a gate token, and its plex.tv calls
    /// reach the gate.
    Fronted {
        /// The request service's own account, as plex.tv knows it.
        account: super::OutsideAccount,
        /// The household's Plex accounts with this server's libraries shared with them.
        members: Vec<PlexMember>,
        /// This server, as plex.tv lists it.
        server: super::OutsideServer,
    },
}

/// A member of the household with this server's libraries shared with them, as the gate
/// answers plex.tv's users for the request service.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct PlexMember {
    /// The id plex.tv holds their account by.
    pub id: String,
    /// The name their account goes by.
    pub name: String,
}

/// One route the gate admits, as it is applied.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Gated {
    /// What it reaches.
    pub target: Target,
    /// The path segment it answers under.
    pub path: String,
    /// Where the gate reaches it.
    pub address: String,
    /// The upstream's majors the stack supports, the only ones the gate forwards to; none
    /// on a curator's route, which speaks `library.curate`.
    pub majors: Vec<u32>,
    /// The credential the gate presents to it.
    pub credential: String,
    /// The SHA-256 of each token the gate admits on it, in lower-case hexadecimal.
    pub tokens: Vec<String>,
}

impl std::fmt::Debug for Gated {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Gated")
            .field("target", &self.target)
            .field("path", &self.path)
            .field("address", &self.address)
            .field("majors", &self.majors)
            .field("tokens", &self.tokens)
            .finish_non_exhaustive()
    }
}

/// One route the gate admits, as it answers it: its credential by its SHA-256 alone.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Admitted {
    /// What it reaches.
    pub target: Target,
    /// The path segment it answers under.
    pub path: String,
    /// Where the gate reaches it.
    pub address: String,
    /// The upstream's majors it forwards to.
    pub majors: Vec<u32>,
    /// The SHA-256 of the credential it presents, in lower-case hexadecimal.
    pub credential: String,
    /// The SHA-256 of each token it admits on it, in lower-case hexadecimal.
    pub tokens: Vec<String>,
}

impl Admitted {
    /// `gated`, as a gate holding it answers it.
    #[must_use]
    pub fn of(gated: &Gated) -> Self {
        Self {
            target: gated.target.clone(),
            path: gated.path.clone(),
            address: gated.address.clone(),
            majors: gated.majors.clone(),
            credential: crate::digest::sha256(&gated.credential),
            tokens: gated.tokens.clone(),
        }
    }
}

/// What became of one call the gate recorded.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum GateOutcome {
    /// Refused, and not passed on.
    Refused,
    /// A removal, passed on.
    Removed,
}

/// One call the gate recorded: never a token, a query string or a body.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct GateEntry {
    /// Its place in the record, counting from one and never reused.
    pub seq: u64,
    /// When, in seconds since the Unix epoch.
    pub at: u64,
    /// The path segment of the route it was made on.
    pub route: String,
    /// Its method, as it was sent.
    pub method: String,
    /// Its path, without a query string.
    pub path: String,
    /// What became of it.
    pub outcome: GateOutcome,
}

/// What the gate recorded after one entry.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct GateRecord {
    /// Every entry after it that the gate still holds, oldest first.
    pub entries: Vec<GateEntry>,
    /// How many entries after it the gate no longer holds.
    pub lost: u64,
}

/// The most characters of a server's own version a gate answers.
pub const LONGEST_VERSION: usize = 64;

/// A route the gate forwards nothing on, because its media server runs a version the route
/// does not support.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct HeldBack {
    /// The path segment it answers under.
    pub route: String,
    /// The version the server said it runs, without control characters and of at most
    /// [`LONGEST_VERSION`] characters.
    pub version: String,
    /// Whether the server said more than `version` holds.
    pub cut: bool,
    /// When the gate first found it so.
    pub since: Instant,
}

impl HeldBack {
    /// `route`, held back `since` its server said it runs `said`.
    #[must_use]
    pub fn of(route: &str, said: &str, since: Instant) -> Self {
        let mut plain = said.chars().filter(|character| !character.is_control());
        let version = plain.by_ref().take(LONGEST_VERSION).collect();
        Self {
            route: route.to_owned(),
            version,
            cut: plain.next().is_some(),
            since,
        }
    }
}

/// A request gate, told every route it admits.
#[async_trait]
pub trait Gating: Send + Sync {
    /// Admit `routes` in place of every route it admits now, and only their tokens.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses.
    async fn admit(&self, routes: &[Gated]) -> Result<(), Failure>;

    /// Every route it admits now.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn admitted(&self) -> Result<Vec<Admitted>, Failure>;

    /// Admit only `tokens`, each a SHA-256 in lower-case hexadecimal, on the route under
    /// the path segment `route`, leaving every credential it holds as it is.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses.
    async fn admit_tokens(&self, route: &str, tokens: &[String]) -> Result<(), Failure>;

    /// Every refusal and forwarded removal it recorded after the entry numbered `after`.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn record(&self, after: u64) -> Result<GateRecord, Failure>;

    /// Every route it forwards nothing on now because of its media server's version.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn held_back(&self) -> Result<Vec<HeldBack>, Failure>;
}

#[cfg(test)]
mod tests;
