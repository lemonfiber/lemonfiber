//! What this machine keeps running on lemonfiber's behalf, and what a change to it did.
//!
//! One of the report families the machine-readable contract is made of; they live in
//! separate files and are re-exported as one, so `crate::model::X` reads the same as it
//! always did.

use std::path::PathBuf;

use serde::Serialize;

use crate::instant::Instant;
use crate::ports::hosting::Manager;

/// What stands between one long-running command and the machine.
///
/// Written with hyphens because these are the words the operator reads and the
/// requirement names, and a reading that spelled them differently would be a
/// second vocabulary for one set of facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Hosting {
    /// Nothing is installed; it runs only while a terminal holds it.
    NotHosted,
    /// Installed, and the manager confirms it is running.
    Hosted,
    /// Installed, and the manager would not say whether it is running.
    InstalledUnverified,
    /// Installed, and the manager says it is not running.
    Stopped,
    /// Installed against a program that is no longer there.
    Orphaned,
    /// This platform has no service manager lemonfiber configures.
    Unsupported,
}

impl Hosting {
    /// Whether anything is installed for it at all.
    #[must_use]
    pub const fn installed(self) -> bool {
        matches!(
            self,
            Self::Hosted | Self::InstalledUnverified | Self::Stopped | Self::Orphaned
        )
    }

    /// Whether this machine is keeping the guarantee the command makes.
    ///
    /// Only one of the six answers yes, which is the point of there being six:
    /// installed, stopped, orphaned and unverified are four different reasons a
    /// guarantee an operator believes is in force is not.
    #[must_use]
    pub const fn keeping(self) -> bool {
        matches!(self, Self::Hosted)
    }
}

/// One long-running command, and what stands between it and this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct HostedCommand {
    /// lemonfiber's own name for it.
    pub name: String,
    /// What it does for as long as it runs, in one sentence.
    pub guarantees: String,
    /// How it is typed in a terminal, which is what hosting installs.
    pub command: String,
    /// What stands between it and the machine.
    pub standing: Hosting,
    /// The service definition installed for it, where there is one.
    pub definition: Option<PathBuf>,
    /// The whole command line that definition runs.
    pub runs: Option<String>,
    /// Where a hosted run writes the words it would have said on a terminal.
    pub output: Option<PathBuf>,
    /// The program the definition names, where nothing is there any more.
    pub missing: Option<PathBuf>,
    /// Whether it is installed with the forms it is to watch over, whether or not it is
    /// installed now.
    pub takes_forms: bool,
    /// The forms the installed guard on the data location guards now; none for every other
    /// command, and where the guard is not installed.
    pub forms: Option<Vec<String>>,
    /// Whether those are the forms last started, which the guard follows, rather than ones it
    /// was installed with.
    pub follows: bool,
    /// How it wakes, for an installed command that wakes on a rhythm.
    pub wakes: Option<HostedWakes>,
}

/// How an installed command that wakes on a rhythm has been waking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct HostedWakes {
    /// The seconds between its wakes.
    pub every_s: u64,
    /// The seconds past them this machine is awake before it is late.
    pub grace_s: u64,
    /// Whether it wakes on time.
    pub state: WakesState,
    /// When the run going on now began, in seconds since the Unix epoch, where it kept that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started: Option<Instant>,
    /// When it last completed a wake, in seconds since the Unix epoch and to within five
    /// minutes, where it ever has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_completed: Option<Instant>,
    /// Its last wake that came to nothing, where none completed since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missed: Option<MissedWake>,
}

/// Whether a hosted command wakes on time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum WakesState {
    /// It completed a wake, or started, no longer ago than its rhythm and its grace.
    OnTime,
    /// This machine has been awake for longer than that since either.
    Late,
    /// It cannot be told.
    Unknown,
}

/// A wake that came to nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct MissedWake {
    /// When it did, in seconds since the Unix epoch.
    pub at: Instant,
    /// Why, in the stack's words.
    pub why: String,
}

/// What one run of this command did to the machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Changed {
    /// The command it acted on.
    pub name: String,
    /// Whether it installed it, rather than took it back.
    pub installed: bool,
    /// Everything it wrote or removed, so nothing goes unnamed in either direction.
    pub touched: Vec<PathBuf>,
    /// Whether it started the command, which only installing does.
    pub started: bool,
    /// Whether this was a rehearsal, in which case nothing above happened.
    pub rehearsed: bool,
    /// The forms the guard on the data location guards from now on; none for every other
    /// command, and where it was taken back.
    pub forms: Option<Vec<String>>,
    /// The forms it guarded before, where it was installed already.
    pub forms_before: Option<Vec<String>>,
}

/// What this machine keeps running on lemonfiber's behalf.
///
/// Defaultable so a test can read one out of a `Result` without a branch it can
/// never take: a closure standing in for the impossible arm is a region no
/// passing run enters, and the coverage gate counts those.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct HostingReport {
    /// The service manager this platform has, or the absence of one.
    pub manager: Manager,
    /// Every long-running command there is, hosted or not.
    pub commands: Vec<HostedCommand>,
    /// What this run changed, where it was asked to change something.
    pub changed: Option<Changed>,
    /// What to do instead, where lemonfiber cannot configure this platform.
    pub instruction: Option<String>,
    /// What is true of this manager and worth knowing before it is relied on.
    pub caveat: Option<String>,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    ///
    /// Said in a field of its own so that a rehearsal is never told from the real run by
    /// its wording alone.
    pub rehearsed: bool,
}

#[cfg(test)]
mod tests;
