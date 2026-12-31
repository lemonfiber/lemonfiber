//! An announce watcher: it reads trackers' announce channels as releases are announced,
//! holds each against the operator's filters and delivers a match to its destination.

use async_trait::async_trait;

use super::{
    AnnounceChoices, AnnounceFilterSet, Credential, CredentialTaken, Failure, Handed,
    HandedFilters, OriginalStanding, OriginalSwitch, Protocol, SettledFilter,
};
use crate::instant::Instant;

/// A download client or a curator an announce watcher delivers a match to.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct AnnounceTarget {
    /// The name the watcher holds it by, which its reads answer it by.
    pub name: String,
    /// The protocol it is reached in.
    pub protocol: Protocol,
    /// The host the watcher reaches it on.
    pub host: String,
    /// The port it listens on.
    pub port: u16,
    /// How the watcher authenticates to it.
    pub credential: Credential,
    /// The media it files, where it is a curator.
    pub media_type: Option<String>,
}

/// Every destination an announce watcher delivers to, handed to it in place of those it
/// holds.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct AnnounceDestinations {
    /// Whether it changes nothing, answering what it would change.
    pub dry_run: bool,
    /// Each destination.
    pub destinations: Vec<AnnounceTarget>,
}

/// Whether an announce channel is connected.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum AnnounceChannelState {
    /// Connected.
    Connected,
    /// Not connected.
    Disconnected,
}

/// One announce channel.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct AnnounceChannel {
    /// The network it is on.
    pub network: String,
    /// Its name.
    pub name: String,
    /// The tracker it announces.
    pub tracker: String,
    /// Whether it is connected.
    pub state: AnnounceChannelState,
    /// When it last delivered a line, or none.
    pub last_line: Option<Instant>,
}

/// A filter's cap: so many grabs inside a window.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct GrabCap {
    /// The grabs allowed inside the window.
    pub grabs: u32,
    /// The window's length, in seconds.
    pub window: u32,
}

/// One filter.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct AnnounceFilter {
    /// Its name.
    pub name: String,
    /// Whether it is enabled.
    pub enabled: bool,
    /// The destination it delivers to, as the watcher names it.
    pub destination: String,
    /// Its cap, or none.
    pub cap: Option<GrabCap>,
    /// The grabs inside the window now.
    pub grabs: u32,
    /// Whether it holds at its cap.
    pub capped: bool,
    /// When it last matched, or none.
    pub last_matched: Option<Instant>,
    /// What the watcher holds it as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = crate::service::since::<1>)]
    pub set: Option<AnnounceFilterSet>,
}

/// Why a match is held.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub enum HeldBecause {
    /// Its filter holds at its cap.
    Capped,
    /// Its destination did not answer.
    Unanswered {
        /// The destination.
        destination: String,
        /// Why, in the watcher's words.
        why: String,
    },
}

/// One match held.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct HeldMatch {
    /// The filter that matched it.
    pub filter: String,
    /// The release.
    pub release: String,
    /// Why it is held.
    pub because: HeldBecause,
}

/// The lines a watcher recorded as unparsed and skipped since it started.
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct AnnounceUnparsed {
    /// How many.
    pub lines: u64,
}

/// One download destination's credential.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct AnnounceDestination {
    /// The destination, as the watcher names it.
    pub name: String,
    /// Whether its credential is taken.
    pub credential: CredentialTaken,
    /// Whether lemonfiber delivers to it no more and left it there, as it took it over from
    /// somebody who may have made it by hand.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub left: bool,
}

/// An announce line to decide.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct AnnounceReplay {
    /// The line.
    pub line: String,
    /// The tracker it was announced on.
    pub tracker: String,
    /// The one filter to hold it against, or none for every filter.
    pub filter: Option<String>,
}

/// Why one filter did not catch a line.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct AnnounceUncaught {
    /// The filter.
    pub filter: String,
    /// Why, in the watcher's words.
    pub why: String,
}

/// The decision a watcher makes of a line.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub enum AnnounceDecision {
    /// One filter caught it.
    Caught {
        /// The filter.
        filter: String,
    },
    /// No filter caught it.
    Uncaught {
        /// Why each did not.
        filters: Vec<AnnounceUncaught>,
    },
    /// The line could not be read.
    Unparsed,
}

/// What the filter a watcher tests an announce line with is named: no filter of the
/// operator's.
pub const TEST_FILTER: &str = "lemonfiber test";

/// A known announce line of a tracker, run through a filter of the test's own.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct AnnounceTested {
    /// The line.
    pub line: String,
    /// The test's own filter, which wants the release the line names.
    pub filter: String,
    /// The decision the watcher made of it.
    pub decision: AnnounceDecision,
}

/// An announce watcher, asked over `release.announce`.
#[async_trait]
pub trait Announcing: Send + Sync {
    /// Each announce channel.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn channels(&self) -> Result<Vec<AnnounceChannel>, Failure>;

    /// Each filter.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn filters(&self) -> Result<Vec<AnnounceFilter>, Failure>;

    /// Each match held.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn held(&self) -> Result<Vec<HeldMatch>, Failure>;

    /// The lines recorded unparsed since it started.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn unparsed(&self) -> Result<AnnounceUnparsed, Failure>;

    /// Each download destination's credential.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn destinations(&self) -> Result<Vec<AnnounceDestination>, Failure>;

    /// Read the filters again, answering those loaded.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses.
    async fn reload(&self) -> Result<Vec<AnnounceFilter>, Failure>;

    /// The decision it makes of `replayed`, grabbing nothing.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable, refuses, or cannot decide a line
    /// without grabbing it.
    async fn replay(&self, replayed: &AnnounceReplay) -> Result<AnnounceDecision, Failure>;

    /// A known announce line of `tracker` run through a filter of the test's own, grabbing
    /// nothing, or none where the watcher knows no line of that tracker.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable, refuses, or cannot decide a line
    /// without grabbing it.
    async fn test_line(&self, tracker: &str) -> Result<Option<AnnounceTested>, Failure>;

    /// Deliver to the destinations `given` names, and no other.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses.
    async fn use_destinations(&self, given: &AnnounceDestinations) -> Result<Handed, Failure>;

    /// What a filter can be made of.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn choices(&self) -> Result<AnnounceChoices, Failure>;

    /// Hold exactly the filters `given` names of those it made, each whole, answering what
    /// became of each; a filter it did not make is left as it is.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses.
    async fn use_filters(&self, given: &HandedFilters) -> Result<Vec<SettledFilter>, Failure>;

    /// Switch a filter it did not make on or off, changing nothing else of it, answering how
    /// it stands.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable, refuses, or made that filter itself.
    async fn switch_original(&self, given: &OriginalSwitch) -> Result<OriginalStanding, Failure>;
}
