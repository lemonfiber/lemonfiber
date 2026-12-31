//! The folder a download client files each category's completed downloads under.

use async_trait::async_trait;

use super::Failure;

/// One category a download client files completed downloads under, and the folder they
/// complete into.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Filed {
    /// The category, as a curator names it on a download it hands the client.
    pub category: String,
    /// The folder a completed download of that category lands in, as the client's
    /// container sees it.
    pub folder: String,
    /// The one folder the client keeps every download beneath, as its container sees it.
    /// Absent where it has a folder for each category.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = crate::service::since::<3>)]
    pub one_folder: Option<String>,
}

impl Filed {
    /// `category` completing into `folder`, on a client with a folder for each.
    #[must_use]
    pub fn landing(category: impl Into<String>, folder: impl Into<String>) -> Self {
        Self {
            category: category.into(),
            folder: folder.into(),
            one_folder: None,
        }
    }
}

/// A download client, asked and told where each category's completed downloads land.
#[async_trait]
pub trait Filing: Send + Sync {
    /// Every category it holds and the completed folder it files each under.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn filed(&self) -> Result<Vec<Filed>, Failure>;

    /// File each category's completed downloads under the folder beside it, making a
    /// category it does not hold yet.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses one of them.
    async fn file_under(&self, folders: &[Filed]) -> Result<(), Failure>;
}
