//! What the command line accepts, and nothing about what it means.
//!
//! Declaration only: the shape of every subcommand and flag, kept apart from the
//! dispatcher that routes them and the translation that turns them into the core's
//! own commands. A flag is added here; what it does is added next door.

mod allowance;
mod bandwidth;
mod beside;
mod companion;
mod credentials;
mod device_keys;
mod downloads;
mod entering;
mod filtering;
mod keys;
mod live;
mod logs;
mod notifying;
mod plugin;
mod pushing;
mod removing;
mod repair;
mod serving;
mod setup;
mod space;
mod starting;
mod trace;

use std::path::PathBuf;

use clap::{CommandFactory, Parser};

mod request;
mod settings;
mod shelf;
mod under;
mod whom;
mod wiring;

pub use under::{
    AlertCommand, Collected, ConfigAction, HostingCommand, HouseholdCommand, Kept, MigrateCommand,
    QualityCommand, QueueCommand, SubtitlesCommand, Taken, UpdateCommand, Wished, Within,
};

// Re-exported rather than reached for through the module they now live in: where a
// flag is declared is this file's business and nobody else's, and moving one would
// otherwise be a change at every call site that names it.
pub use allowance::{RawAllowance, RawUnrated};
pub use bandwidth::RawBandwidth;
pub use companion::{CompanionCommand, RawCompanion};
pub use credentials::{Granting, RawCredentials};
pub use device_keys::{DeviceKeyCommand, RawDeviceKey};
pub use downloads::{DownloadsCommand, RawDownloads};
pub use entering::{RawCode, RawInvite, RawReissue};
pub use keys::{KeyCommand, RawKey};
pub use live::{RawPlay, RawTune, Watching};
pub use logs::RawLogs;
pub use notifying::{NotifyCommand, NotifyKind, NotifyRetries, NotifySecrets, RawNotify};
pub use plugin::{Authoring, Given, PluginCommand};
pub use pushing::{PushEndpointCommand, RawPushEndpoint};
pub use removing::{RawRemoval, RawRemoving};
pub use repair::{Fixing, Mending, RawDoctor};
pub use serving::{Asked, RawPass, RawUi};
pub use setup::RawSetup;
pub use space::{RawSpace, RawStopSeeding};
pub use starting::{RawDown, RawRestart, RawSwitch, RawUp};
pub use trace::RawTrace;
pub use whom::RawWhom;

// Re-exported so that `cli::Request` still names it: where the subcommands are
// written down is this file's business, and moving them would otherwise be a change
// at every call site that matches on one.
pub use beside::{
    AnnounceCommand, Beside, CleanupCommand, CrossSeedCommand, MetricsCommand, PlaybackStatsCommand,
};
pub use filtering::{FilterCommand, RawCondition, RawFilter};
pub use request::Request;
pub use settings::SettingsCommand;
pub use shelf::RawShelf;
pub use wiring::WiringCommand;

/// Set up and run your media stack.
#[derive(Debug, Parser)]
#[command(name = "lemonfiber", version, about)]
pub struct Cli {
    /// Print machine-readable output.
    #[arg(long, global = true)]
    pub json: bool,

    /// Say what would happen, and change nothing.
    #[arg(long, global = true)]
    pub dry_run: bool,

    /// Take the stack from a run that claimed it and did not give it back.
    #[arg(long, global = true)]
    pub force: bool,

    /// Operate a stack directory of your own instead of the built-in one.
    #[arg(long, global = true, value_name = "PATH")]
    pub stack_dir: Option<PathBuf>,

    /// Keep lemonfiber's own configuration under a directory of your own.
    #[arg(long, global = true, value_name = "PATH")]
    pub config_dir: Option<PathBuf>,

    /// Keep lemonfiber's own data under a directory of your own.
    #[arg(long, global = true, value_name = "PATH")]
    pub data_dir: Option<PathBuf>,

    /// What was asked for, or nothing at all — which is the terminal interface.
    #[command(subcommand)]
    pub command: Option<Request>,
}

/// What this binary can do, as clap renders it.
///
/// Here rather than at the edge because it is a property of the parser, and the
/// one place that prints it should not also be the place that knows how.
#[must_use]
pub fn help() -> String {
    Cli::command().render_long_help().to_string()
}

#[cfg(test)]
mod tests;
