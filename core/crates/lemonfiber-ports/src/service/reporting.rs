//! What a media server reports of what is played on it: each session playing now, and the
//! plays its own playback reporting holds.

use async_trait::async_trait;

use super::{EpisodeNumbers, Failure, Medium};
use crate::instant::Instant;

/// What one play was of, as the server holds it.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct PlayedItem {
    /// The identifier the server tells it apart by.
    pub id: String,
    /// What it is called, in the words the server holds it under: an episode's own name
    /// where it is an episode.
    pub title: String,
    /// The series an episode belongs to, where it is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
    /// Where an episode falls in its series, where the server says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episode: Option<EpisodeNumbers>,
    /// Which of the kinds this product deals in it is.
    pub medium: Medium,
}

/// One session playing now, as the media server lists it.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Streaming {
    /// The identifier the server gives the session, the same for as long as it plays.
    pub session: String,
    /// The identifier the server files the account it plays under by.
    pub account: String,
    /// What it plays.
    pub item: PlayedItem,
    /// How far into the item it is, in whole seconds, where the device reported it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<u64>,
    /// How long the item runs, in whole seconds, where the server knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<u64>,
    /// Whether it is paused rather than playing.
    pub paused: bool,
    /// What the device it plays on calls itself.
    pub device: String,
    /// The app it plays in.
    pub client: String,
}

/// One play the server's playback reporting holds.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Played {
    /// The identifier the server files the account it played under by.
    pub account: String,
    /// What it played.
    pub item: PlayedItem,
    /// When it started.
    pub started: Instant,
    /// The furthest it got into the item, in whole seconds, where reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<u64>,
    /// How long the item runs, in whole seconds, where the server knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<u64>,
    /// What the device it played on calls itself.
    pub device: String,
}

/// What a media server reports of what is played on it.
#[async_trait]
pub trait Reporting: Send + Sync {
    /// Each session playing now, for every account.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the server is unreachable or refuses.
    async fn sessions(&self) -> Result<Vec<Streaming>, Failure>;

    /// The plays the server's playback reporting holds that started at `since` or later,
    /// oldest first, `most` of them; nothing where the server keeps no playback reporting.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the server is unreachable or refuses.
    async fn played(&self, since: Instant, most: u32) -> Result<Option<Vec<Played>>, Failure>;
}
