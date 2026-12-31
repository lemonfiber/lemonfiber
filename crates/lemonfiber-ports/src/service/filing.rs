//! The folder a download client files each category's completed downloads under.

use std::path::Path;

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
    /// The folder the client puts a download without a category in, as its container sees
    /// it, the same on every entry. Absent where the client does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(transform = crate::service::since::<3>)]
    pub uncategorised: Option<String>,
}

impl Filed {
    /// `category` completing into `folder`, on a client with a folder for each.
    #[must_use]
    pub fn landing(category: impl Into<String>, folder: impl Into<String>) -> Self {
        Self {
            category: category.into(),
            folder: folder.into(),
            one_folder: None,
            uncategorised: None,
        }
    }

    /// The folder a client that answers `filed` puts a download without a category in;
    /// nothing where no entry says.
    #[must_use]
    pub fn without_a_category(filed: &[Self]) -> Option<&str> {
        filed.iter().find_map(|one| one.uncategorised.as_deref())
    }

    /// Whether every entry of `filed` that names a folder for downloads without a category
    /// names the same one.
    ///
    /// # Errors
    ///
    /// Which two folders are named, where two are.
    pub fn agreeing(filed: &[Self]) -> Result<(), String> {
        let first = Self::without_a_category(filed);
        let other = filed
            .iter()
            .filter_map(|one| one.uncategorised.as_deref())
            .find(|named| first.map(Path::new) != Some(Path::new(named)));
        match (first, other) {
            (Some(first), Some(other)) => Err(format!(
                "it names two folders for downloads without a category, {first} and {other}"
            )),
            _ => Ok(()),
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
