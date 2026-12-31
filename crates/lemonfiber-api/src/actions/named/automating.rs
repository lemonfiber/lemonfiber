//! The acts on the automations a stack runs beside its services: a cross-seed pass and its
//! proof, an announce watcher's filters read again, a line replayed and its proof, a
//! backfill of playback statistics asked, their proof and the viewing history deleted, a
//! library cleanup plan drawn, applied and proved, the metrics dashboards written again and
//! the pipeline proved, and a member's own viewing history hidden or shown again.

use lemonfiber_core::app::{
    AnnounceAction, Automating, CleanupAction, Command, CrossSeedAction, MetricsAction,
    PlaybackStatsAction, WatchedAction,
};

use super::{Arguments, Refused};

/// Every act on an automation.
const ABOUT: [&str; 14] = [
    "cross-seed-search",
    "cross-seed-prove",
    "announce-reload",
    "announce-replay",
    "announce-prove",
    "playback-stats-backfill",
    "playback-stats-prove",
    "playback-stats-forget",
    "cleanup-plan",
    "cleanup-apply",
    "cleanup-prove",
    "metrics-regenerate",
    "metrics-prove",
    "watched-hide",
];

/// Whether this action acts on an automation.
pub(super) fn about_automations(action: &str) -> bool {
    ABOUT.contains(&action)
}

/// What the action asks the core for.
///
/// # Errors
///
/// Where a replay names no tracker, an apply names no plan, or hiding a viewing history says
/// not whether to hide it.
pub(super) fn asked_for(action: &str, given: Arguments) -> Result<Command, Refused> {
    let missing = |argument: &str| Refused::Missing {
        action: action.to_owned(),
        argument: argument.to_owned(),
    };
    Ok(Command::Automations(match action {
        "playback-stats-backfill" => Automating::PlaybackStats(PlaybackStatsAction::Backfill),
        "playback-stats-prove" => Automating::PlaybackStats(PlaybackStatsAction::Prove),
        "playback-stats-forget" => Automating::PlaybackStats(PlaybackStatsAction::Forget {
            confirm: given.confirm,
        }),
        "cleanup-plan" => Automating::Cleanup(CleanupAction::Plan),
        "cleanup-apply" => Automating::Cleanup(CleanupAction::Apply {
            id: given.id.ok_or_else(|| missing("id"))?,
        }),
        "cleanup-prove" => Automating::Cleanup(CleanupAction::Prove),
        "metrics-regenerate" => Automating::Metrics(MetricsAction::Regenerate),
        "metrics-prove" => Automating::Metrics(MetricsAction::Prove),
        "watched-hide" => Automating::Watched(WatchedAction::Hide {
            member: String::new(),
            hidden: given.hidden.ok_or_else(|| missing("hidden"))?,
        }),
        "cross-seed-search" => Automating::CrossSeed(CrossSeedAction::Search),
        "cross-seed-prove" => Automating::CrossSeed(CrossSeedAction::Prove),
        "announce-reload" => Automating::Announce(AnnounceAction::Reload),
        "announce-replay" => Automating::Announce(AnnounceAction::Replay {
            line: given.line.unwrap_or_default(),
            tracker: given.tracker.ok_or_else(|| missing("tracker"))?,
            filter: given.filter,
        }),
        _ => Automating::Announce(AnnounceAction::Prove),
    }))
}
