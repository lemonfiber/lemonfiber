//! The reads of the automations a stack runs beside its services: each one with its
//! proof, cross-seeding, announce-driven grabbing, playback statistics and the metrics
//! pipeline each read whole, and a member's own viewing history.

use lemonfiber_core::app::{
    AnnounceAction, Automating, Command, CrossSeedAction, MetricsAction, PlaybackStatsAction,
    WatchedAction,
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

/// The metrics pipeline: where it stands, each service scraped or unmonitored, each series
/// missing, the days kept, the bytes held and the projected growth.
pub const METRICS: &str = "/api/metrics";

/// A member's own viewing history: each title, when they watched it and how far through.
pub const WATCHED: &str = "/api/watched";

/// What `read`, one of this module's reads, asks for, as `member` where it is theirs.
pub(super) fn asked(read: &str, member: Option<String>) -> Command {
    Command::Automations(match read {
        CROSS_SEED => Automating::CrossSeed(CrossSeedAction::Show),
        ANNOUNCE => Automating::Announce(AnnounceAction::Show),
        PLAYBACK_STATS => Automating::PlaybackStats(PlaybackStatsAction::Show),
        METRICS => Automating::Metrics(MetricsAction::Show),
        WATCHED => Automating::Watched(WatchedAction::Show {
            member: member.unwrap_or_default(),
        }),
        _ => Automating::List,
    })
}
