//! A quality sync: the preset it holds a curator's quality profiles to.

use async_trait::async_trait;

use super::{Applied, Failure, FormatScore};
use crate::instant::Instant;
use crate::media::preset::Preset;
use crate::media::Kind;

/// One curator, and the preset its profiles are held to.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Profiled {
    /// What the curator files.
    pub which: Kind,
    /// The host the sync reaches the curator on.
    pub host: String,
    /// The port the curator listens on.
    pub port: u16,
    /// The curator's own key.
    pub api_key: String,
    /// The preset its profiles are held to.
    pub preset: Preset,
}

impl std::fmt::Debug for Profiled {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Profiled")
            .field("which", &self.which)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("preset", &self.preset)
            .finish_non_exhaustive()
    }
}

/// A hand-edited quality sync configuration and what putting the profiles back writes in
/// its place, both whole, as the sync answers them: unmasked, so read by nothing before
/// the core has masked each.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Edited {
    /// The configuration file, as the upstream's configuration directory names it.
    pub path: String,
    /// The whole of what is on disk.
    pub on_disk: String,
    /// The whole of what putting the profiles back writes in its place.
    pub preset: String,
}

impl std::fmt::Debug for Edited {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Edited")
            .field("path", &self.path)
            .field("on_disk", &format_args!("{} bytes", self.on_disk.len()))
            .field("preset", &format_args!("{} bytes", self.preset.len()))
            .finish()
    }
}

/// What putting the profiles back over a hand edit came to.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Reapplied {
    /// The configuration it replaced and what it wrote, or none where the configuration
    /// was the adapter's own.
    pub replaced: Option<Edited>,
    /// When the profiles are in force.
    pub applied: Applied,
}

/// One quality profile as the catalogue gives it, with the score it gives each custom
/// format.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct IntendedProfile {
    /// Its name.
    pub name: String,
    /// The least total a release must score to be taken.
    pub minimum: i32,
    /// The total past which nothing is upgraded.
    pub cutoff: i32,
    /// The score it gives each custom format.
    pub scores: Vec<FormatScore>,
}

/// What the catalogue, as the sync holds it, gives one curator's preset.
#[derive(
    Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Intended {
    /// Each custom format, by name.
    pub formats: Vec<String>,
    /// Each quality profile.
    pub profiles: Vec<IntendedProfile>,
    /// When the sync last ran against the curator, or none where it never has.
    pub ran: Option<Instant>,
}

/// What a quality sync read of the catalogue for one curator.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(tag = "catalogue", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Catalogued {
    /// The catalogue was read.
    Read {
        /// What it gives the preset.
        intended: Intended,
    },
    /// The catalogue could not be read, and nothing of it is answered.
    Unreadable {
        /// Why, in the sync's words.
        why: String,
    },
}

/// A quality sync, told the preset each curator's profiles are held to.
#[async_trait]
pub trait Syncing: Send + Sync {
    /// Hold the curator of `profiled.which` to `profiled.preset`, at once or once it
    /// restarts.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses.
    async fn apply(&self, profiled: &Profiled) -> Result<Applied, Failure>;

    /// The preset it last applied to the curator of `which`, or none.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn applied(&self, which: Kind) -> Result<Option<Preset>, Failure>;

    /// The hand-edited configuration putting `profiled` back would replace and what it
    /// would write in its place, or none, with nothing written.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn edited(&self, profiled: &Profiled) -> Result<Option<Edited>, Failure>;

    /// Hold the curator of `profiled.which` to `profiled.preset` over a hand edit, and
    /// the configuration it replaced and what it wrote.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or refuses.
    async fn reapply(&self, profiled: &Profiled) -> Result<Reapplied, Failure>;

    /// What the catalogue, as the sync holds it, gives the preset `profiled` holds its
    /// curator to, with nothing written.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] where it is unreachable or answers unreadably.
    async fn intended(&self, profiled: &Profiled) -> Result<Catalogued, Failure>;
}
