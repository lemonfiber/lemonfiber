//! An indexer source: a service serving a Torznab API of its own, which the core registers
//! with the indexer search so the curators search it as they search every other indexer.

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

/// A Torznab indexer handed to the indexer search, added under its tag or brought to what it
/// is given where the one held by its name carries that tag.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TorznabIndexer {
    /// Whether it changes nothing, answering what it would change.
    pub dry_run: bool,
    /// The indexer, named by the core.
    pub name: String,
    /// The whole Torznab API, on the stack's network.
    pub url: String,
    /// The key the API takes.
    pub api_key: String,
    /// Each Torznab category it serves, by number.
    pub categories: Vec<u32>,
    /// The tag the core owns, which it adds the indexer under and knows its own by.
    pub tag: String,
    /// Whether the key is written over the one held by that name under the tag, whether or
    /// not that one can be read, from minor 4; left out where not.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[schemars(transform = crate::service::since::<REKEYED_FROM>)]
    pub rekey: bool,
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
            .finish_non_exhaustive()
    }
}

/// What handing the indexer search a Torznab indexer came to.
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

/// The Torznab indexers an indexer search is handed.
#[async_trait]
pub trait AddsIndexers: Send + Sync {
    /// Add `indexer` under its tag, or bring the Torznab indexer it holds by that name to it
    /// where that one carries the tag, leaving one without the tag as it is, and changing
    /// nothing where `indexer.dry_run` says so.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable, refuses it or answers unreadably.
    async fn add_indexer(&self, indexer: &TorznabIndexer) -> Result<IndexerAdded, Failure>;
}

#[cfg(test)]
mod tests;
