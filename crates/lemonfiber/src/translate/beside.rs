//! What runs beside the stack, as the command line asks for it: the watcher outside it,
//! and each automation.

use lemonfiber::cli::{
    AnnounceCommand, Beside, CleanupCommand, CrossSeedCommand, FilterCommand, MetricsCommand,
    PlaybackStatsCommand, RawCondition, RawFilter,
};
use lemonfiber_core::app::{
    AnnounceAction, Automating, CleanupAction, Command, Condition, CrossSeedAction, DraftedFilter,
    DraftedLimit, FilterAction, FilterChange, MetricsAction, PlaybackStatsAction, Wanting, Which,
};
use lemonfiber_core::ports::service::AnnounceWants;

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
        AnnounceCommand::Filter(asked) => filter(*asked),
        AnnounceCommand::Prove => AnnounceAction::Prove,
    }))
}

fn filter(asked: FilterCommand) -> AnnounceAction {
    let switch = |name, enabled| FilterAction::Switch {
        which: Which::Name(name),
        revision: None,
        enabled,
    };
    AnnounceAction::Filter(match asked {
        FilterCommand::Show => return AnnounceAction::Show,
        FilterCommand::Add {
            name,
            destination,
            off,
            about,
        } => {
            let change = changed(None, None, Vec::new(), about);
            FilterAction::Save {
                drafted: Box::new(DraftedFilter {
                    name,
                    enabled: !off,
                    trackers: change.trackers.unwrap_or_default(),
                    destination,
                    limit: change.limit,
                    wants: change.wants.made_to(AnnounceWants::default()),
                    priority: change.priority.unwrap_or_default(),
                }),
                replaces: None,
                confirm: false,
            }
        }
        FilterCommand::Edit {
            name,
            rename,
            destination,
            clear,
            confirm,
            about,
        } => FilterAction::Amend {
            name,
            change: Box::new(changed(rename, destination, clear, about)),
            confirm,
        },
        FilterCommand::On { name } => switch(name, true),
        FilterCommand::Off { name } => switch(name, false),
        FilterCommand::Remove { name, confirm } => FilterAction::Remove {
            which: Which::Name(name),
            revision: None,
            confirm,
        },
    })
}

/// What is changed of a filter, a list nobody named left as it is.
fn changed(
    name: Option<String>,
    destination: Option<String>,
    clear: Vec<RawCondition>,
    about: RawFilter,
) -> FilterChange {
    FilterChange {
        name,
        trackers: named(about.tracker),
        destination,
        limit: about.limit.map(|(grabs, per)| DraftedLimit { grabs, per }),
        wants: Wanting {
            cleared: clear.into_iter().map(condition).collect(),
            words: named(about.word),
            without: named(about.without),
            titles: named(about.title),
            years: named(about.year),
            resolutions: named(about.resolution),
            sources: named(about.source),
            codecs: named(about.codec),
            groups: named(about.group),
            without_groups: named(about.without_group),
            smallest: about.smallest,
            largest: about.largest,
            categories: named(about.category),
            freeleech: about.freeleech,
        },
        priority: about.priority,
    }
}

/// The condition `raw` names.
const fn condition(raw: RawCondition) -> Condition {
    match raw {
        RawCondition::Word => Condition::Words,
        RawCondition::Without => Condition::Without,
        RawCondition::Title => Condition::Titles,
        RawCondition::Year => Condition::Years,
        RawCondition::Resolution => Condition::Resolutions,
        RawCondition::Source => Condition::Sources,
        RawCondition::Codec => Condition::Codecs,
        RawCondition::Group => Condition::Groups,
        RawCondition::WithoutGroup => Condition::WithoutGroups,
        RawCondition::Category => Condition::Categories,
        RawCondition::Smallest => Condition::Smallest,
        RawCondition::Largest => Condition::Largest,
        RawCondition::Freeleech => Condition::Freeleech,
    }
}

/// The values named, or nothing where none was.
fn named<T>(values: Vec<T>) -> Option<Vec<T>> {
    (!values.is_empty()).then_some(values)
}
