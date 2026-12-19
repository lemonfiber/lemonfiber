//! What a rehearsal of an automation's command, or of a member's own viewing history, comes to.

use super::{reads, reports, Asked};
use crate::automations::{Automating, MetricsAction};
use crate::model::kind;

/// What a rehearsal of an automation's command answers: its read, or the report of what it
/// would have asked.
pub(super) const fn described(asked: &Automating) -> Asked {
    match asked {
        Automating::List => reads("automations"),
        Automating::CrossSeed(_) => reports("cross-seed", &[kind::CROSS_SEED]),
        Automating::Announce(_) => reports("announce", &[kind::ANNOUNCE]),
        Automating::PlaybackStats(_) => reports("playback-stats", &[kind::PLAYBACK_STATS]),
        Automating::Cleanup(_) => reports("cleanup", &[kind::CLEANUP]),
        Automating::Metrics(MetricsAction::Dashboard { .. }) => {
            reports("metrics", &[kind::METRICS_DASHBOARD])
        }
        Automating::Metrics(_) => reports("metrics", &[kind::METRICS]),
        Automating::Watched(_) => reports("viewing-history", &[kind::VIEWING_HISTORY]),
    }
}
