//! What runs beside the stack, as the command line asks for it: the watcher outside it,
//! and each automation.

use lemonfiber::cli::{
    AnnounceCommand, Beside, CleanupCommand, CrossSeedCommand, MetricsCommand, PlaybackStatsCommand,
};
use lemonfiber_core::app::{
    AnnounceAction, Automating, CleanupAction, Command, CrossSeedAction, MetricsAction,
    PlaybackStatsAction,
};

/// What watches the stack from outside, or each automation running beside it.
pub(crate) fn beside(asked: Beside) -> Command {
    match asked {
        Beside::Watcher => Command::Watcher,
        Beside::Automations => Command::Automations(Automating::List),
        Beside::CrossSeed(action) => cross_seed(action),
        Beside::Announce(action) => announce(action),
        Beside::PlaybackStats(action) => playback_stats(action),
        Beside::Cleanup(action) => cleanup(action),
        Beside::Metrics(action) => metrics(action),
    }
}

fn cleanup(action: CleanupCommand) -> Command {
    Command::Automations(Automating::Cleanup(match action {
        CleanupCommand::Show => CleanupAction::Show,
        CleanupCommand::Plan => CleanupAction::Plan,
        CleanupCommand::Apply { id } => CleanupAction::Apply { id },
        CleanupCommand::Prove => CleanupAction::Prove,
    }))
}

const fn metrics(action: MetricsCommand) -> Command {
    Command::Automations(Automating::Metrics(match action {
        MetricsCommand::Show => MetricsAction::Show,
        MetricsCommand::Scrape => MetricsAction::Scrape,
        MetricsCommand::Regenerate => MetricsAction::Regenerate,
        MetricsCommand::Prove => MetricsAction::Prove,
    }))
}

const fn playback_stats(action: PlaybackStatsCommand) -> Command {
    Command::Automations(Automating::PlaybackStats(match action {
        PlaybackStatsCommand::Show => PlaybackStatsAction::Show,
        PlaybackStatsCommand::Backfill => PlaybackStatsAction::Backfill,
        PlaybackStatsCommand::Prove => PlaybackStatsAction::Prove,
        PlaybackStatsCommand::Forget { confirm } => PlaybackStatsAction::Forget { confirm },
        PlaybackStatsCommand::Record => PlaybackStatsAction::Record,
    }))
}

const fn cross_seed(action: CrossSeedCommand) -> Command {
    Command::Automations(Automating::CrossSeed(match action {
        CrossSeedCommand::Show => CrossSeedAction::Show,
        CrossSeedCommand::Search => CrossSeedAction::Search,
        CrossSeedCommand::Prove => CrossSeedAction::Prove,
    }))
}

fn announce(action: AnnounceCommand) -> Command {
    Command::Automations(Automating::Announce(match action {
        AnnounceCommand::Show => AnnounceAction::Show,
        AnnounceCommand::Reload => AnnounceAction::Reload,
        AnnounceCommand::Replay {
            line,
            tracker,
            filter,
        } => AnnounceAction::Replay {
            line,
            tracker,
            filter,
        },
        AnnounceCommand::Prove => AnnounceAction::Prove,
    }))
}
