//! A curator's files of a title, and some of them deleted while the title stays followed,
//! which library cleanup asks.

use async_trait::async_trait;

use super::{CuratorId, EpisodeNumbers, Failure};
use crate::media::Kind;

/// One file a curator holds of a title.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct CuratedFile {
    /// The curator's id for the file.
    pub id: CuratorId,
    /// Each episode it is of, by its season and number; none for a film.
    pub episodes: Vec<EpisodeNumbers>,
    /// Where it is, as the curator holds it.
    pub path: String,
    /// How large it is, in bytes.
    pub size: u64,
}

/// What asking a curator to delete one file came to.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Deletion {
    /// It was deleted.
    Deleted,
    /// It was gone already, by other means.
    AlreadyGone,
}

/// One file a curator was asked to delete, and what that came to.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct DeletedFile {
    /// The curator's id for the file.
    pub id: CuratorId,
    /// What deleting it came to.
    pub came_to: Deletion,
}

/// A curator's files of a title, read and deleted.
#[async_trait]
pub trait Clearing: Send + Sync {
    /// Each file it holds of the title it holds as `id`.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unsupported`] where it files neither series nor films, and
    /// [`Failure`] where it is unreachable or refuses.
    async fn files(&self, kind: Kind, id: &CuratorId) -> Result<Vec<CuratedFile>, Failure>;

    /// Delete the files `files` names of the title it holds as `id` and no other, stop
    /// monitoring what each was of, and keep the title followed.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unsupported`] where it files neither series nor films, and
    /// [`Failure`] where it is unreachable or refuses.
    async fn delete_files(
        &self,
        kind: Kind,
        id: &CuratorId,
        files: &[CuratorId],
    ) -> Result<Vec<DeletedFile>, Failure>;
}
