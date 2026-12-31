//! What one run was asked about how the media is held: how good it should look, and the
//! subtitle finder beside it.
//!
//! Its own file beside the other command actions. Showing states what each preset
//! means and what it costs; the rest act, and each carries only what its own act
//! needs rather than a shared bag of fields most of them would leave empty.

use crate::ports::media::Kind;
use crate::ports::service::SubtitledItem;
use crate::quality::Preset;
use crate::reconfigure::Yes;

/// What a quality command asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QualityAction {
    /// Show the choice in force and what each preset means and costs.
    Show,
    /// Choose a preset — for everything, or for one media type — and record it.
    Set {
        /// The preset to choose.
        preset: Preset,
        /// The media type it applies to, or the whole library where absent.
        media_type: Option<String>,
        /// How far the operator has said yes: unsaid, the choice is only reviewed; typed,
        /// one this host would have to transcode in software is not recorded.
        yes: Yes,
    },
    /// Re-assert the recorded preset over a hand-edited quality sync config — the
    /// explicit consent to let the preset win where a run would preserve the edit.
    Reapply,
    /// Reconcile each curator a quality sync holds to what the catalogue gives its preset:
    /// the diff recorded in the journal and applied, or on a rehearsal only answered.
    Sync,
    /// Explain a release's score as the curator filing `kind` scores it.
    Explain {
        /// What files the release.
        kind: Kind,
        /// The release, by its title.
        release: String,
    },
}

/// What a subtitles command asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// Name the household's subtitle languages, most wanted first, asking nothing of the
    /// finder.
    Languages,
}
