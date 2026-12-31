//! Cross-seeding as the operator reads it: where it stands, the last pass, what it matched
//! for each local item, whether the torrent client takes its credential, and the proof of
//! its wiring.

use schemars::JsonSchema;
use serde::Serialize;

use super::Proof;
use crate::ports::service::{CrossSeedPass, IndexerCredential, MatchedItem};

/// Cross-seeding, and what a cross-seed command did with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct CrossSeedReport {
    /// Where it stands.
    pub state: CrossSeedState,
    /// The tool, by the service id it runs under.
    pub tool: String,
    /// Whether the wiring is proved.
    pub proof: Proof,
    /// The last pass, or the one running; absent where none has run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass: Option<CrossSeedPass>,
    /// Each local item that pass matched, and what it decided for each match.
    pub items: Vec<MatchedItem>,
    /// Whether the torrent client takes the tool's credential.
    pub client: ClientStanding,
    /// Each indexer's credential.
    pub indexers: Vec<IndexerCredential>,
    /// What could not be read of it, each with why, in words: absent from the rest, and not
    /// read as nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unread: Vec<String>,
    /// What asking a pass came to; absent where none was asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub searched: Option<Searched>,
    /// Whether the proof asked for did not run, because another one was running: the proof
    /// answered is the last one kept.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub testing: bool,
    /// Whether this was a rehearsal: a pass asked adds nothing, and answers what it would.
    pub rehearsed: bool,
}

/// Where cross-seeding stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum CrossSeedState {
    /// The proof has not held.
    Unproven,
    /// Proved, with nothing else to say.
    Ready,
    /// A pass is running.
    Searching,
    /// The last pass added a match, seeding from the files on disk.
    Seeding,
    /// An indexer failed the last pass.
    Degraded,
    /// The last pass ended adding nothing.
    NoMatch,
}

/// Whether the torrent client takes the cross-seed tool's credential.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case", tag = "state")]
pub enum ClientStanding {
    /// It does.
    Accepted,
    /// It does not, and nothing is added until it does.
    Halted {
        /// Why, in the tool's words.
        why: String,
    },
}

/// What asking a cross-seed pass came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case", tag = "state")]
pub enum Searched {
    /// A pass started.
    Started,
    /// A pass was already running, so none started.
    Busy,
    /// The tool did not start one.
    Unanswered {
        /// Why, in the tool's words.
        why: String,
    },
}
