//! What one run was asked about the subtitle finder.

use crate::ports::service::SubtitledItem;

/// What a subtitles command asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubtitlesAction {
    /// Show where the finder stands, the language profile, each provider, each item missing
    /// a wanted language, and the proof of its wiring.
    Show,
    /// Fetch now: for the one item named, or for every item missing a wanted language.
    Fetch {
        /// The item, or every item missing a wanted language where absent.
        item: Option<SubtitledItem>,
    },
    /// Prove the wiring: the finder's own answers and a test fetch for an item the core
    /// picks.
    Prove,
}
