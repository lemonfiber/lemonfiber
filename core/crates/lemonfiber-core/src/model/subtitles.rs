//! The subtitle finder as the operator reads it: where it stands, the language profile,
//! each provider, each item missing a wanted language, and the proof of its wiring.

use schemars::JsonSchema;
use serde::Serialize;

use super::Proof;
use crate::ports::service::{
    MissingSubtitles, SubtitlePlacement, SubtitleProviderState, SubtitledItem, UnfoundSubtitle,
};

/// The subtitle finder, and what a subtitles command did with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SubtitlesReport {
    /// Where the finder stands.
    pub state: SubtitlesState,
    /// The finder, by the service id it runs under; absent where the stack has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finder: Option<String>,
    /// The household's language profile: each wanted language as an ISO 639-1 code, most
    /// wanted first; empty where it is unset.
    pub languages: Vec<String>,
    /// Each provider the finder offers.
    pub providers: Vec<SubtitleProviderRead>,
    /// Each item the finder tracks that lacks a wanted language.
    pub missing: Vec<MissingSubtitles>,
    /// Whether the wiring is proved.
    pub proof: Proof,
    /// What each fetch asked for came to; empty where none was asked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fetched: Vec<ItemFetched>,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    pub rehearsed: bool,
}

/// Where a subtitle finder stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SubtitlesState {
    /// No provider is in use, a curator is not watched, or the stack has no finder.
    Unconfigured,
    /// No language profile is set, so nothing is sought.
    NoProfile,
    /// No test fetch has placed a subtitle in a wanted language.
    Unproven,
    /// The test fetch placed a subtitle in a wanted language.
    Ready,
    /// A fetch is running.
    Fetching,
    /// Proved, and no tracked item lacks a wanted language.
    Complete,
    /// A provider in use is refused, rate-limited or unavailable.
    Degraded,
}

/// One provider a subtitle finder offers, and whether it is in use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SubtitleProviderRead {
    /// Its name, as the finder names it.
    pub name: String,
    /// Whether it needs a paid tier.
    pub paid: bool,
    /// Whether it needs an account.
    pub account: bool,
    /// Where it stands.
    pub state: SubtitleProviderState,
    /// Whether the finder uses it.
    pub in_use: bool,
}

/// What a fetch for one item came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ItemFetched {
    /// The item.
    pub item: SubtitledItem,
    /// What the fetch came to.
    pub outcome: FetchOutcome,
}

/// What a fetch came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case", tag = "state")]
pub enum FetchOutcome {
    /// The finder fetched.
    Fetched {
        /// Each subtitle placed.
        placed: Vec<SubtitlePlacement>,
        /// Each wanted language none was found in.
        unfound: Vec<UnfoundSubtitle>,
    },
    /// A rehearsal: the fetch a real run would ask for.
    Rehearsed,
    /// The finder did not fetch.
    Unanswered {
        /// Why, in the finder's words.
        why: String,
    },
}
