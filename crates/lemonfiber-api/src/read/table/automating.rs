//! The reads of the automations a stack runs beside its services: each one with its
//! proof, cross-seeding, announce-driven grabbing, playback statistics, library cleanup and
//! the metrics pipeline each read whole with its dashboards one at a time, and a member's own
//! viewing history.

use lemonfiber_core::app::{
    AnnounceAction, Automating, CleanupAction, Command, CrossSeedAction, MetricsAction,
    PlaybackStatsAction, WatchedAction,
};

/// Each automation the stack runs beside its services, with whether it works.
pub const AUTOMATIONS: &str = "/api/automations";

/// Cross-seeding: where it stands, the last pass, what it matched, whether the torrent client
/// takes its credential, and the proof of its wiring.
pub const CROSS_SEED: &str = "/api/cross-seed";

/// Announce-driven grabbing: where it stands, each channel, each filter, each match held,
/// the lines left unparsed, and the proof of its wiring.
pub const ANNOUNCE: &str = "/api/announce";

/// Playback statistics: whether the record of viewing works, the backfill, the days kept and
/// each day's totals, naming nobody and no title.
pub const PLAYBACK_STATS: &str = "/api/playback-stats";

/// Library cleanup: where it stands, its proof, the plan drawn last with each candidate's
/// space, rule and evidence, and what the last apply came to, naming nobody.
pub const CLEANUP: &str = "/api/cleanup";

/// The metrics pipeline: where it stands, each service scraped or unmonitored, each series
/// missing, the days kept, the bytes held and the projected growth.
pub const METRICS: &str = "/api/metrics";

/// One dashboard of the metrics pipeline, named in the path: each panel with its series over
/// `range` whole seconds, at most 500 points a series.
pub const METRICS_DASHBOARD: &str = "/api/metrics/dashboards/{name}";

/// A member's own viewing history: each title, when they watched it and how far through.
pub const WATCHED: &str = "/api/watched";

/// Every read this module answers.
pub(super) const READS: [&str; 7] = [
    AUTOMATIONS,
    CROSS_SEED,
    ANNOUNCE,
    PLAYBACK_STATS,
    CLEANUP,
    METRICS,
    WATCHED,
];

/// What `read`, one of this module's reads, asks for, as `member` where it is theirs.
pub(super) fn asked(read: &str, member: Option<String>) -> Command {
    Command::Automations(match read {
        CROSS_SEED => Automating::CrossSeed(CrossSeedAction::Show),
        ANNOUNCE => Automating::Announce(AnnounceAction::Show),
        PLAYBACK_STATS => Automating::PlaybackStats(PlaybackStatsAction::Show),
        CLEANUP => Automating::Cleanup(CleanupAction::Show),
        METRICS => Automating::Metrics(MetricsAction::Show),
        WATCHED => Automating::Watched(WatchedAction::Show {
            member: member.unwrap_or_default(),
        }),
        _ => Automating::List,
    })
}

/// The dashboard `name` names, drawn over `range` as it was written.
pub(super) fn dashboard(name: Option<String>, range: Option<String>) -> Command {
    Command::Automations(Automating::Metrics(MetricsAction::Dashboard {
        name: name.unwrap_or_default(),
        range,
    }))
}
