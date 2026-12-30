//! What the command line asks of the announce filters lemonfiber keeps.

use clap::{Args, Subcommand, ValueEnum};

/// What to do with the announce filters.
#[derive(Debug, Subcommand)]
pub enum FilterCommand {
    /// Show each filter, with its limit and what it grabbed inside it.
    Show,
    /// Make a filter. It needs a limit on what it downloads.
    Add {
        /// Its name.
        name: String,
        /// The destination it delivers to, as `lemonfiber announce show` lists it.
        #[arg(long)]
        destination: String,
        /// Make it switched off.
        #[arg(long)]
        off: bool,
        /// Everything else about it.
        #[command(flatten)]
        about: RawFilter,
    },
    /// Change a filter, leaving what is not named as it is. Of one made in the announce
    /// watcher's own screen a copy is made that is lemonfiber's own, and the original is
    /// switched off and stays there; without `--confirm` it only says so.
    Edit {
        /// The filter, by its name.
        name: String,
        /// The name to give it.
        #[arg(long, value_name = "NAME")]
        rename: Option<String>,
        /// The destination it delivers to, as `lemonfiber announce show` lists it.
        #[arg(long)]
        destination: Option<String>,
        /// Take a condition away; name one or more.
        #[arg(long, value_name = "CONDITION")]
        clear: Vec<RawCondition>,
        /// Go ahead with a copy of one made in the announce watcher's own screen.
        #[arg(long)]
        confirm: bool,
        /// Everything else about it.
        #[command(flatten)]
        about: RawFilter,
    },
    /// Switch a filter on.
    On {
        /// The filter, by its name.
        name: String,
    },
    /// Switch a filter off, keeping it.
    Off {
        /// The filter, by its name.
        name: String,
    },
    /// Remove a filter; without `--confirm` it says which and removes nothing.
    Remove {
        /// The filter, by its name.
        name: String,
        /// Go ahead and remove it.
        #[arg(long)]
        confirm: bool,
    },
}

/// A condition of a filter, as it is named to take it away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RawCondition {
    /// The words its name holds.
    Word,
    /// The words its name does not hold.
    Without,
    /// The titles.
    Title,
    /// The years.
    Year,
    /// The resolutions.
    Resolution,
    /// The sources.
    Source,
    /// The codecs.
    Codec,
    /// The release groups.
    Group,
    /// The release groups it is not from.
    WithoutGroup,
    /// The categories.
    Category,
    /// The least it holds.
    Smallest,
    /// The most it holds.
    Largest,
    /// Freeleech alone.
    Freeleech,
}

/// What a filter is held to, each part left out where it is not named.
#[derive(Debug, Clone, Default, Args)]
pub struct RawFilter {
    /// The most it downloads in an hour, a day or a week, such as `5/day`.
    #[arg(long, value_name = "NUMBER/hour|day|week", value_parser = limited)]
    pub limit: Option<(serde_json::Number, String)>,
    /// A tracker it is held against; name one or more.
    #[arg(long, value_name = "TRACKER")]
    pub tracker: Vec<String>,
    /// A word the release's name holds; any one of those named.
    #[arg(long, value_name = "WORD")]
    pub word: Vec<String>,
    /// A word the release's name does not hold.
    #[arg(long, value_name = "WORD")]
    pub without: Vec<String>,
    /// A title; any one of those named.
    #[arg(long)]
    pub title: Vec<String>,
    /// A year; any one of those named.
    #[arg(long)]
    pub year: Vec<u16>,
    /// A resolution, such as `1080p`; any one of those named.
    #[arg(long)]
    pub resolution: Vec<String>,
    /// A source, such as `WEB-DL`; any one of those named.
    #[arg(long)]
    pub source: Vec<String>,
    /// A codec, such as `x265`; any one of those named.
    #[arg(long)]
    pub codec: Vec<String>,
    /// A release group; any one of those named.
    #[arg(long)]
    pub group: Vec<String>,
    /// A release group it is not from.
    #[arg(long, value_name = "GROUP")]
    pub without_group: Vec<String>,
    /// A category, as the tracker names it; any one of those named.
    #[arg(long)]
    pub category: Vec<String>,
    /// The least the release holds, such as `2GiB`.
    #[arg(long, value_name = "SIZE", value_parser = sized)]
    pub smallest: Option<u64>,
    /// The most the release holds, such as `20GiB`.
    #[arg(long, value_name = "SIZE", value_parser = sized)]
    pub largest: Option<u64>,
    /// Whether it takes only what is freeleech.
    #[arg(long, num_args = 0..=1, default_missing_value = "true", require_equals = true)]
    pub freeleech: Option<bool>,
    /// The order it is asked in, the highest first.
    #[arg(long, allow_hyphen_values = true)]
    pub priority: Option<i32>,
}

/// One `NUMBER/WINDOW` as the number and the window, split at the first `/`. Whether either
/// is a limit is the core's to say.
fn limited(given: &str) -> Result<(serde_json::Number, String), String> {
    given
        .split_once('/')
        .and_then(|(grabs, per)| Some((grabs.parse().ok()?, per.to_owned())))
        .ok_or_else(|| format!("{given} is not a number an hour, day or week, such as 5/day"))
}

/// A size as it is written, in bytes.
fn sized(given: &str) -> Result<u64, String> {
    lemonfiber_words::bytes::read(given)
        .ok_or_else(|| format!("{given} is not a size, such as 4GiB"))
}
