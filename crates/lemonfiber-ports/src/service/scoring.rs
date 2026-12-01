//! A curator's custom formats and the scores its quality profiles give them, read from the
//! curator itself so a quality sync is proved by what the curator holds and not by what the
//! sync says it wrote.

use async_trait::async_trait;

use super::Failure;

/// One custom format a curator holds.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct CustomFormat {
    /// The identifier the curator assigned.
    pub id: u32,
    /// Its name.
    pub name: String,
}

/// The score a quality profile gives one custom format, by the format's name.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct FormatScore {
    /// The custom format, by name.
    pub format: String,
    /// The score.
    pub score: i32,
}

/// One quality profile a curator holds, with the score it gives each custom format.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct ScoredProfile {
    /// The identifier the curator assigned.
    pub id: u32,
    /// Its name.
    pub name: String,
    /// The least total a release must score to be taken.
    pub minimum: i32,
    /// The total past which nothing is upgraded.
    pub cutoff: i32,
    /// The score it gives each custom format.
    pub scores: Vec<FormatScore>,
}

/// Every custom format a curator holds, and every quality profile with its scores.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Scored {
    /// Each custom format.
    pub formats: Vec<CustomFormat>,
    /// Each quality profile.
    pub profiles: Vec<ScoredProfile>,
}

/// The custom formats a curator matches a release's title against.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Matched {
    /// Each custom format it matches, by name.
    pub formats: Vec<String>,
    /// The quality profile of the title it parses the release as, or none where it parses it
    /// as nothing it holds.
    pub profile: Option<u32>,
}

/// A curator's custom formats: read, one removed, and those a release matches.
#[async_trait]
pub trait CustomFormats: Send + Sync {
    /// Every custom format it holds, and every quality profile with its scores.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unsupported`] where it holds no custom formats, and [`Failure`]
    /// where it is unreachable or refuses.
    async fn custom_formats(&self) -> Result<Scored, Failure>;

    /// Remove the custom format it holds as `id`.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unsupported`] where it holds no custom formats, and [`Failure`]
    /// where it is unreachable or refuses.
    async fn remove_custom_format(&self, id: u32) -> Result<(), Failure>;

    /// The custom formats it matches the release titled `release` against.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unsupported`] where it holds no custom formats, and [`Failure`]
    /// where it is unreachable or refuses.
    async fn matched(&self, release: &str) -> Result<Matched, Failure>;
}
