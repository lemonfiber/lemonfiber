//! Which long-running command was named, and what was asked about it.
//!
//! The list of them is here rather than at any surface, because what must be true
//! of it is that it holds every command that outlives the request that started it
//! — and a list kept beside one surface is a list the next surface copies.
//!
//! Three of the four outlive a terminal by running for weeks. The fourth outlives one
//! by being started again at every login, which is the same promise arrived at from
//! the other direction, and is why it belongs on this list rather than on one of its
//! own: what an operator wants to know is what this machine keeps doing for them,
//! and whether a given answer is a process that never exits or a process that starts
//! afresh is not the question they are asking.

use super::household::Arranged;
use super::Command;
use crate::app::{MetricsAction, PlaybackStatsAction};
use crate::automations::Automating;

/// A command this machine can be asked to keep running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hostable {
    /// The guard on the data location.
    Watch,
    /// The clock that closes requests nobody ruled on.
    Expiring,
    /// The hourly wake that learns what the line carries and looks for a newer lemonfiber.
    Upkeep,
    /// The start that brings the stack back after this machine restarts.
    Boot,
    /// The recorder of what the media server plays.
    Playback,
    /// The scraper of each exporter the stack declares.
    Metrics,
}

/// Every one of them.
pub const HOSTABLE: [Hostable; 6] = [
    Hostable::Watch,
    Hostable::Expiring,
    Hostable::Upkeep,
    Hostable::Boot,
    Hostable::Playback,
    Hostable::Metrics,
];

impl Hostable {
    /// lemonfiber's own name for it, which is the word an operator types.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Watch => "watch",
            Self::Expiring => "expiring",
            Self::Upkeep => "upkeep",
            Self::Boot => "boot",
            Self::Playback => "playback",
            Self::Metrics => "metrics",
        }
    }

    /// The one that word names, or nothing where it names none of them.
    #[must_use]
    pub fn named(word: &str) -> Option<Self> {
        HOSTABLE.into_iter().find(|one| one.name() == word)
    }

    /// What it does for as long as it is running, in one sentence.
    #[must_use]
    pub const fn guarantees(self) -> &'static str {
        match self {
            Self::Watch => {
                "stops the stack if the data location disappears, passes the forwarded port of \
                 the VPN on, clears stuck downloads where that is on, and removes the subtitles \
                 of titles that were deleted"
            }
            Self::Expiring => "closes requests nobody has ruled on, and tells whoever asked why",
            Self::Upkeep => {
                "learns what the line carries and looks for a newer lemonfiber, every hour"
            }
            Self::Boot => {
                "brings the stack back after this machine restarts, and says so if it \
                           could not"
            }
            Self::Playback => "records what the media server plays, for playback statistics",
            Self::Metrics => {
                "scrapes each exporter the stack declares and keeps what it reads, and answers \
                 the stack's services that reach lemonfiber"
            }
        }
    }

    /// Whether it is started against forms, which one of them is and three are not.
    ///
    /// The boot start is the interesting no. It very much runs against forms — but
    /// which ones is the answer a record gives at the moment it runs, because the
    /// whole point of it is to bring back whatever was last running. Forms baked into
    /// a definition at install time would be forms frozen on the day somebody
    /// installed it, which is the one answer that is certainly wrong.
    #[must_use]
    pub(crate) const fn takes_forms(self) -> bool {
        matches!(self, Self::Watch)
    }

    /// Whether a run of it is over once its work is done, rather than going on.
    #[must_use]
    pub const fn runs_once(self) -> bool {
        matches!(self, Self::Boot)
    }

    /// The words after the program — the command as it would have been typed.
    #[must_use]
    pub fn arguments(self, forms: &[String]) -> Vec<String> {
        match self {
            Self::Watch => std::iter::once("watch".to_owned())
                .chain(forms.iter().cloned())
                .collect(),
            Self::Expiring => vec!["household".to_owned(), "expiring".to_owned()],
            Self::Upkeep => vec!["upkeep".to_owned()],
            Self::Boot => vec!["up".to_owned(), "--at-boot".to_owned()],
            Self::Playback => vec!["playback-stats".to_owned(), "record".to_owned()],
            Self::Metrics => vec!["metrics".to_owned(), "scrape".to_owned()],
        }
    }
}

impl Command {
    /// Whether it goes on for as long as it is left, so that what holds its start up is waited
    /// for rather than its end.
    pub(crate) const fn goes_on(&self) -> bool {
        matches!(
            self,
            Self::Watch { .. }
                | Self::Upkeep
                | Self::Expiring(Arranged::AsAgreed)
                | Self::Automations(
                    Automating::Metrics(MetricsAction::Scrape)
                        | Automating::PlaybackStats(PlaybackStatsAction::Record)
                )
        )
    }
}

/// What one run was asked to do about what this machine keeps running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keeping {
    /// Say what is hosted, what is not, and what this platform can do about it.
    Read,
    /// Hand one of them to the machine.
    Install {
        /// Which one.
        what: Hostable,
        /// The forms it guards, for the one that guards forms.
        forms: Vec<String>,
    },
    /// Take one of them back off the machine.
    Remove {
        /// Which one.
        what: Hostable,
    },
    /// Take the job of a service that runs on its schedule back off the machine.
    RemoveRun {
        /// The service, by its id.
        service: String,
    },
}

#[cfg(test)]
mod tests;
