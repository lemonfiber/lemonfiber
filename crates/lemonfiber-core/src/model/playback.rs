//! Playback statistics as the operator reads them, and a member's own viewing history as
//! that member reads it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Proof;
use crate::instant::Instant;
use crate::ports::service::{EpisodeNumbers, Medium};

/// Whether the record of viewing works, and what a playback-stats command did with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct PlaybackStatsReport {
    /// Where it stands.
    pub state: PlaybackState,
    /// Whether the record is proved against the media server.
    pub proof: Proof,
    /// Whether this machine runs the recorder.
    pub hosted: bool,
    /// When a session was last heard; absent where none has been.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_heard: Option<Instant>,
    /// How far the backfill from the server's playback reporting has come.
    pub backfill: PlaybackBackfill,
    /// How many days are kept.
    pub keep_days: u32,
    /// Each day kept, oldest first, with its totals, naming no member and no title.
    pub days: Vec<PlaybackDay>,
    /// Whether the figures are the last known while the media server does not answer.
    pub stale: bool,
    /// Why members' viewing history counts as off, where whether it is on cannot be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history_unread: Option<String>,
    /// What deleting the viewing history kept per member came to; absent where that was not
    /// asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgetting: Option<HistoryForgetting>,
    /// When the viewing history kept per member was last deleted; absent where it never was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted: Option<Instant>,
    /// Whether that deletion was finished; absent where it never was deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deletion: Option<HistoryDeletion>,
    /// Whether this was a rehearsal: a backfill asked for asks nothing, and nothing is
    /// deleted.
    pub rehearsed: bool,
}

/// What deleting the viewing history kept per member came to, naming no member and no title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct HistoryForgetting {
    /// Whether it was deleted.
    pub state: Forgetting,
    /// How many plays kept per member went, or would go.
    pub plays: u64,
    /// Of how many titles library cleanup deleted the change journal said when they were last
    /// played, which went or would go too. Their title, path and the rule that chose them stay.
    pub cleaned: u64,
    /// From when library cleanup can draw a plan again once they are gone; absent where it can
    /// at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cleanup_from: Option<Instant>,
}

/// Whether the last deletion of the viewing history kept per member was finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum HistoryDeletion {
    /// All of it went.
    Finished,
    /// It was cut off: the recorder finishes it at its next wake.
    CutOff,
}

/// Whether the viewing history kept per member was deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Forgetting {
    /// Nothing was deleted: it was not agreed to, or this was a rehearsal.
    Unconfirmed,
    /// It was deleted, for good; each day's totals stay.
    Done,
}

/// Where playback statistics stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PlaybackState {
    /// No media server answers what is played on it.
    Unconfigured,
    /// The proof has not held.
    Verifying,
    /// Sessions are recorded and read back.
    Ingesting,
    /// The backfill has reached the newest play the server reports.
    Backfilled,
    /// The server keeps no playback reporting, so only what was heard is held.
    ForwardOnly,
    /// The media server does not answer; the figures are the last known.
    Degraded,
}

/// How far the backfill has come.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct PlaybackBackfill {
    /// Whether the server keeps playback reporting to backfill from.
    pub reporting: PlaybackReporting,
    /// Where the history kept begins: the oldest play held, or the instant the recorder
    /// began listening where nothing older was backfilled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub horizon: Option<Instant>,
    /// The start of the newest play the backfill has taken; absent before its first page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reached: Option<Instant>,
    /// Whether it has reached the newest play the server reports.
    pub done: bool,
    /// Whether the recorder is asked to look again at its next wake.
    pub asked: bool,
}

/// Whether the media server keeps playback reporting.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum PlaybackReporting {
    /// It does.
    Kept,
    /// It does not, so nothing older than the recorder's first wake is held.
    NotKept,
    /// It has not been asked yet.
    #[default]
    Unasked,
}

/// One day's totals, naming no member and no title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct PlaybackDay {
    /// The day, in UTC, as `YYYY-MM-DD`.
    pub day: String,
    /// How many plays started on it.
    pub plays: u64,
    /// How many seconds were watched on it.
    pub seconds: u64,
}

/// A member's own viewing history, as that member reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ViewingHistoryReport {
    /// Whether it is kept and answered.
    pub state: HistoryState,
    /// Where the record's history begins; absent where nothing has been recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub begins: Option<Instant>,
    /// What they watched, newest first; none while it is off or hidden.
    pub plays: Vec<WatchedPlay>,
    /// Whether this was a rehearsal: hiding or showing it changed nothing.
    pub rehearsed: bool,
}

/// Whether a member's viewing history is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum HistoryState {
    /// It is kept and answered.
    Kept,
    /// The operator turned members' history off, so none is kept or answered.
    Off,
    /// The member hid it, so it is answered to nobody until they show it again.
    Hidden,
}

/// One thing a member watched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct WatchedPlay {
    /// What it is called: an episode's own name where it is one.
    pub title: String,
    /// The series an episode belongs to, where it is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
    /// Where an episode falls in its series, where the server says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub episode: Option<EpisodeNumbers>,
    /// Which kind of thing it is.
    pub medium: Medium,
    /// When they started it.
    pub watched: Instant,
    /// How far through they got.
    pub completion: Completion,
}

/// How far through a play got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "kebab-case", tag = "state")]
pub enum Completion {
    /// Watched to the end, or near enough.
    Finished,
    /// Part of the way.
    Partly {
        /// How far, in whole percent.
        percent: u8,
    },
    /// The device reported no position, so how far is not known.
    Unknown,
}
