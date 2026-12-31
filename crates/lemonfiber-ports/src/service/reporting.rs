//! What a media server reports of what is played on it: each session playing now, and the
//! plays its own playback reporting holds.

use async_trait::async_trait;

use super::{EpisodeNumbers, Failure, Medium};
use crate::instant::Instant;
use crate::media::Kind;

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
    /// How many seconds of it were played, where reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
}

/// A film or a series asked after.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct TitleAsked {
    /// The kind of media it is.
    pub kind: Kind,
    /// Its catalogue reference.
    pub reference: i64,
    /// What it is called.
    pub title: String,
}

/// When each account last played a title, as the media server keeps it.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct TitlePlays {
    /// Each account it speaks for, one switched off included, by the identifier the server
    /// files it by.
    pub accounts: Vec<String>,
    /// Whether that is every account it holds.
    pub whole: bool,
    /// Each episode it holds of the series by that reference; none for a film.
    pub episodes: Vec<EpisodeNumbers>,
    /// When each account last started each item; an account it speaks for that is not here for
    /// an item it holds has no play of it.
    pub plays: Vec<LastPlay>,
}

/// When one account last started one item of a title, finished or not.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct LastPlay {
    /// The identifier the server files the account by.
    pub account: String,
    /// The episode; none for a film.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episode: Option<EpisodeNumbers>,
    /// When it was last started.
    pub at: Instant,
    /// Whether it was of an item the server holds no catalogue reference for, that goes by the
    /// title's name.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_name: bool,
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

    /// When each account last played each of `titles`, in their order: a film, or every episode
    /// of a series, in whichever copy the server holds of it; nothing for a title it holds
    /// none of by its reference. Plays of an item without a reference that goes by the title's
    /// name are answered as plays of it too, each saying so.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the server is unreachable or refuses.
    async fn last_played(&self, titles: &[TitleAsked]) -> Result<Vec<Option<TitlePlays>>, Failure>;
}
