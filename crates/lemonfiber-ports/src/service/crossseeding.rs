//! A cross-seed tool: it finds other trackers' torrents describing data the torrent client
//! already holds and seeds them from the files on disk.

use async_trait::async_trait;

use super::{Credential, Failure, Handed, Protocol};
use crate::instant::Instant;

/// Where a cross-seed tool links its matches and the roots it searches the data of, as
/// the upstream sees them.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct CrossSeedPaths {
    /// The directory it links each match into.
    pub link_directory: String,
    /// Each root it searches the data of.
    pub sources: Vec<String>,
}

/// The torrent client a cross-seed tool adds its matches to, handed to it.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct CrossSeedClient {
    /// Whether it changes nothing, answering what it would change.
    pub dry_run: bool,
    /// The host the tool reaches the client on.
    pub host: String,
    /// The port it listens on.
    pub port: u16,
    /// The protocol it is reached in.
    pub protocol: Protocol,
    /// How the tool authenticates to it.
    pub credential: Credential,
}

/// One indexer's torznab feed, as the service searching it reaches it.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TorznabFeed {
    /// The indexer, as the operator names it.
    pub name: String,
    /// The whole feed, on the stack's network.
    pub url: String,
    /// The key the feed takes.
    pub api_key: String,
}

impl std::fmt::Debug for TorznabFeed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TorznabFeed")
            .field("name", &self.name)
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

/// Every indexer a cross-seed tool searches, handed to it in place of those it holds.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct CrossSeedIndexers {
    /// Whether it changes nothing, answering what it would change.
    pub dry_run: bool,
    /// Each indexer's feed.
    pub indexers: Vec<TorznabFeed>,
}

/// A pass asked of a cross-seed tool.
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
pub struct CrossSeedAsked {
    /// Whether the pass adds nothing, answering what it would add.
    pub dry_run: bool,
}

/// What asking a pass came to.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum CrossSeedStarted {
    /// The pass started.
    Started,
    /// A pass is running already, and no other was started.
    Busy,
}

/// How one indexer answered a pass.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub enum IndexerAnswered {
    /// It answered every search the pass asked of it.
    Answered,
    /// It failed during the pass, which went on with the others.
    Failed {
        /// Why, in the tool's words.
        why: String,
    },
}

/// One indexer a pass asked.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct CrossSeedIndexer {
    /// The indexer, as the tool names it.
    pub name: String,
    /// How it answered.
    pub answered: IndexerAnswered,
}

/// The last pass, or the one running.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct CrossSeedPass {
    /// When it started.
    pub started: Instant,
    /// When it ended, or none while it runs.
    pub ended: Option<Instant>,
    /// Whether it was a dry run.
    pub dry_run: bool,
    /// Each indexer it asked.
    pub indexers: Vec<CrossSeedIndexer>,
}

/// How a link was formed.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum CrossSeedLink {
    /// A hardlink, sharing the source's inode.
    Hardlink,
    /// A symlink, where a hardlink could not form.
    Symlink,
}

/// What a pass decided for one match.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub enum MatchDecision {
    /// Added to the torrent client, seeding from the files on disk.
    Added {
        /// The link it formed.
        link: String,
        /// How.
        kind: CrossSeedLink,
    },
    /// What a dry run would add.
    WouldAdd,
    /// The layout differs, as an enclosing folder on one side only does.
    NearMiss {
        /// The difference, in the tool's words.
        difference: String,
    },
    /// Only part of the data matches.
    Partial {
        /// Each piece the household does not hold.
        missing: Vec<String>,
    },
    /// Left alone.
    Skipped {
        /// The exclusion, or the tracker it already seeds on, in the tool's words.
        why: String,
    },
    /// Refused, because the source and the link are not on one filesystem.
    Refused {
        /// The source.
        source: String,
        /// Where the link would have formed.
        link: String,
    },
}

/// One match a pass decided.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct CrossSeedMatch {
    /// The tracker the match is on.
    pub tracker: String,
    /// What was decided.
    pub decision: MatchDecision,
}

/// One local item a pass matched, and each match.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct MatchedItem {
    /// The item, as the torrent client names it.
    pub item: String,
    /// Each match.
    pub matches: Vec<CrossSeedMatch>,
}

/// Whether a credential is taken.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub enum CredentialTaken {
    /// It is taken.
    Accepted,
    /// It is refused.
    Refused {
        /// Why, in the tool's words.
        why: String,
    },
}

/// One indexer's credential.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct IndexerCredential {
    /// The indexer, as the tool names it.
    pub name: String,
    /// Whether it is taken.
    pub credential: CredentialTaken,
}

/// The torrent client's credential and each indexer's.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct CrossSeedCredentials {
    /// The torrent client's.
    pub client: CredentialTaken,
    /// Each indexer's.
    pub indexers: Vec<IndexerCredential>,
}

/// What searching for an item the torrent client holds came to.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub enum CrossSeedTested {
    /// An indexer answered a torrent of the item's data.
    Matched {
        /// The item, as the torrent client names it.
        item: String,
        /// The indexer that answered it.
        indexer: String,
        /// The directory the item is in, as the upstream sees it.
        directory: String,
    },
    /// No indexer did.
    Unmatched {
        /// The item, as the torrent client names it.
        item: String,
    },
    /// The torrent client holds nothing to search for.
    NothingHeld,
    /// No indexer was searched.
    Unsearched {
        /// Why, in the tool's words.
        why: String,
    },
}

/// What the file the core tests cross-seeding with is named, where the torrent client holds
/// nothing, and the torrent of it.
pub const CROSS_SEED_TEST_FILE: &str = "lemonfiber-cross-seed-test.txt";

/// A file the core wrote for a cross-seed tool to test with.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct CrossSeedTestFile {
    /// Its path, as the upstream sees it.
    pub path: String,
}

/// Whether a second torrent of the core's file was matched with the first.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub enum TestFileMatch {
    /// It was.
    Matched,
    /// It was not.
    Unmatched {
        /// Why, in the tool's words.
        why: String,
    },
}

/// What testing with the core's file came to.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct CrossSeedFileTested {
    /// Whether it was matched.
    pub matched: TestFileMatch,
    /// The torrent the tool could not take out of the client again, by its name, or none.
    pub left: Option<String>,
}

/// A cross-seed tool, asked over `torrent.crossseed`.
#[async_trait]
pub trait CrossSeeding: Send + Sync {
    /// Where it links its matches and the roots it searches.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn paths(&self) -> Result<CrossSeedPaths, Failure>;

    /// Start one pass as `asked` says, answering at once.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses.
    async fn search(&self, asked: CrossSeedAsked) -> Result<CrossSeedStarted, Failure>;

    /// The last pass, or the one running, or none where it never ran one.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn pass(&self) -> Result<Option<CrossSeedPass>, Failure>;

    /// Each local item that pass matched, and what it decided for each match.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn matches(&self) -> Result<Vec<MatchedItem>, Failure>;

    /// The torrent client's credential and each indexer's.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn credentials(&self) -> Result<CrossSeedCredentials, Failure>;

    /// One item the torrent client holds searched for, adding nothing: another for each
    /// `turn`, until each was.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable, or what a search it began came to is not
    /// known.
    async fn test_match(&self, turn: u32) -> Result<CrossSeedTested, Failure>;

    /// `file` tested in place of an item: a private torrent of it, naming no tracker, added
    /// to the client and taken out again, and a second matched with it.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses.
    async fn test_file(&self, file: &CrossSeedTestFile) -> Result<CrossSeedFileTested, Failure>;

    /// Add matches to the torrent client `given` names.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses.
    async fn use_client(&self, given: &CrossSeedClient) -> Result<Handed, Failure>;

    /// Search the indexers `given` names, and no other.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses.
    async fn use_indexers(&self, given: &CrossSeedIndexers) -> Result<Handed, Failure>;
}

#[cfg(test)]
mod tests;
