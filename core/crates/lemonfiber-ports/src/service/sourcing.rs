//! An indexer source: a service serving a Torznab API of its own, which the core registers
//! with the indexer search so the curators search it as they search every other indexer,
//! and the operator's own indexer, handed on the same way; either taken back out once the
//! core no longer offers it.

use async_trait::async_trait;

use super::{Failure, Identity};

/// The Torznab API an indexer source serves, as a service on the stack's network reaches it.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TorznabApi {
    /// The whole API, on the stack's network.
    pub url: String,
    /// The key the API takes.
    pub api_key: String,
    /// Each Torznab category it serves, by number.
    pub categories: Vec<u32>,
}

impl std::fmt::Debug for TorznabApi {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TorznabApi")
            .field("url", &self.url)
            .field("categories", &self.categories)
            .finish_non_exhaustive()
    }
}

/// A service serving a Torznab API of its own.
#[async_trait]
pub trait Sourcing: Send + Sync {
    /// Its own name for itself and the version it reports.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn identity(&self) -> Result<Identity, Failure>;

    /// The Torznab API it serves.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn torznab(&self) -> Result<TorznabApi, Failure>;
}

/// The minor of `indexer.search@1` from which a Torznab indexer handed on carries `rekey`.
pub const REKEYED_FROM: u32 = 4;

/// The minor of `indexer.search@1` from which an indexer handed on carries its protocol,
/// and one the core added can be taken back out through `remove_indexer`.
pub const PROTOCOL_AND_REMOVAL_FROM: u32 = 5;

/// The protocol an indexer's releases are fetched over, which decides what the indexer
/// search holds it as.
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
#[serde(rename_all = "kebab-case")]
pub enum IndexerProtocol {
    /// Fetched as torrents: held as a Torznab indexer.
    #[default]
    Torrent,
    /// Fetched from Usenet: held as a Newznab indexer.
    Usenet,
}

impl IndexerProtocol {
    /// Whether it is [`Self::Torrent`], the protocol an indexer handed without one is read
    /// as.
    #[must_use]
    pub const fn is_torrent(&self) -> bool {
        matches!(self, Self::Torrent)
    }

    /// The name it is written under.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Torrent => "torrent",
            Self::Usenet => "usenet",
        }
    }

    /// The protocol named `name`, letter case aside, where it names one.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        [Self::Torrent, Self::Usenet]
            .into_iter()
            .find(|protocol| protocol.as_str().eq_ignore_ascii_case(name.trim()))
    }
}

/// An indexer handed to the indexer search, added under its tag or brought to what it is
/// given where the one held by its name carries that tag: a Torznab one, or from minor 5 a
/// Newznab one where its protocol is Usenet.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TorznabIndexer {
    /// Whether it changes nothing, answering what it would change.
    pub dry_run: bool,
    /// The indexer, named by the core.
    pub name: String,
    /// The whole Torznab or Newznab API.
    pub url: String,
    /// The key the API takes.
    pub api_key: String,
    /// Each category it serves, by number.
    pub categories: Vec<u32>,
    /// The tag the core owns, which it adds the indexer under and knows its own by.
    pub tag: String,
    /// Whether the key is written over the one held by that name under the tag, whether or
    /// not that one can be read, from minor 4; left out where not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[schemars(transform = crate::service::since::<REKEYED_FROM>)]
    pub rekey: bool,
    /// The protocol its releases are fetched over, from minor 5; left out where it is
    /// torrent, which one handed without it is read as.
    #[serde(default, skip_serializing_if = "IndexerProtocol::is_torrent")]
    #[schemars(transform = crate::service::since::<PROTOCOL_AND_REMOVAL_FROM>)]
    pub protocol: IndexerProtocol,
}

impl std::fmt::Debug for TorznabIndexer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TorznabIndexer")
            .field("dry_run", &self.dry_run)
            .field("name", &self.name)
            .field("url", &self.url)
            .field("categories", &self.categories)
            .field("tag", &self.tag)
            .field("rekey", &self.rekey)
            .field("protocol", &self.protocol)
            .finish_non_exhaustive()
    }
}

/// What handing the indexer search an indexer came to.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum IndexerAdded {
    /// It held none by that name, and holds it now.
    Added,
    /// It held one by that name under the tag, brought to what it was given.
    Changed,
    /// It held one by that name under the tag, as it was given.
    Unchanged,
    /// It holds one by that name without the tag, which the core did not add and which is
    /// left as it is.
    Untagged,
}

/// The indexers an indexer search is handed.
#[async_trait]
pub trait AddsIndexers: Send + Sync {
    /// Add `indexer` under its tag as its protocol holds it, or bring the indexer it holds
    /// by that name to it where that one carries the tag, leaving one without the tag as it
    /// is, refusing one held under the other protocol, and changing nothing where
    /// `indexer.dry_run` says so.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable, refuses it or answers unreadably.
    async fn add_indexer(&self, indexer: &TorznabIndexer) -> Result<IndexerAdded, Failure>;
}

/// An indexer the core asks the indexer search to take back out, by the name and tag it
/// added it under.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct IndexerRemoval {
    /// Whether it changes nothing, answering what it would do.
    pub dry_run: bool,
    /// The indexer, by the name the core added it under.
    pub name: String,
    /// The tag the core owns, without which the indexer held by that name is left.
    pub tag: String,
}

/// What asking the indexer search to take an indexer back out came to.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum IndexerRemoved {
    /// It held one by that name under the tag, and holds it no longer.
    Removed,
    /// It holds none by that name.
    Absent,
    /// It holds one by that name without the tag, which the core did not add and which is
    /// left as it is.
    Untagged,
}

/// The indexers an indexer search is asked to take back out.
#[async_trait]
pub trait RemovesIndexers: Send + Sync {
    /// Remove the indexer it holds by `removal.name` where that one carries
    /// `removal.tag`, leaving one without the tag as it is, and changing nothing where
    /// `removal.dry_run` says so.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable, refuses it or answers unreadably.
    async fn remove_indexer(&self, removal: &IndexerRemoval) -> Result<IndexerRemoved, Failure>;
}

#[cfg(test)]
mod tests;
