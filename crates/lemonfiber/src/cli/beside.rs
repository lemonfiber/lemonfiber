//! What runs beside the stack, each its own command: the watcher outside it, and each
//! automation with the verbs under it.

use clap::Subcommand;

use super::FilterCommand;

/// What runs beside the stack, each its own command.
#[derive(Debug, Subcommand)]
pub enum Beside {
    /// Say each automation running beside the stack, and whether it is proved to work.
    Automations,
    /// Say what the outside watcher sees beside what each of its monitors covers, and what
    /// no active monitor covers.
    Watcher,
    /// Show cross-seeding, start a pass, or prove its wiring.
    #[command(subcommand, name = "cross-seed")]
    CrossSeed(CrossSeedCommand),
    /// Show announce-driven grabbing, read its filters again, replay a line, or prove its
    /// wiring.
    #[command(subcommand)]
    Announce(AnnounceCommand),
    /// Show whether the record of viewing works, ask for a backfill, prove it, or record.
    #[command(subcommand, name = "playback-stats")]
    PlaybackStats(PlaybackStatsCommand),
    /// Show library cleanup, draw a plan, apply one, or prove it.
    #[command(subcommand)]
    Cleanup(CleanupCommand),
    /// Show where the metrics pipeline stands, or scrape.
    #[command(subcommand)]
    Metrics(MetricsCommand),
}

/// What to do with library cleanup.
#[derive(Debug, Clone, Subcommand)]
pub enum CleanupCommand {
    /// Show where cleanup stands, its proof, the plan drawn last and what the last apply
    /// came to, naming nobody.
    Show,
    /// Draw a plan: each file nobody has played within the idle days, with the space it
    /// reclaims, the rule that chose it and its evidence, removing nothing.
    ///
    /// Where nobody listened to the media server for a while, that server is asked when each
    /// title was last played, and a title it cannot settle is left out. A title that was
    /// watched for the first time in that while and marked as unplayed afterwards leaves no
    /// trace there, so read the plan before you apply it.
    Plan,
    /// Apply the plan drawn as `id`, drawing it again first and removing nothing where it
    /// has changed.
    Apply {
        /// The plan's id, as `lemonfiber cleanup plan` answered it.
        id: String,
    },
    /// Prove cleanup: the record of playback, the media server, the request service and
    /// every curator read.
    Prove,
}

/// What to do with the metrics pipeline.
#[derive(Debug, Clone, Copy, Subcommand)]
pub enum MetricsCommand {
    /// Show where the metrics pipeline stands: its proof, each service scraped or
    /// unmonitored, whether it answered its last scrape, each series it declares that is
    /// missing, each dashboard with each panel that draws nothing and whether it was changed
    /// by hand, the renderer, the days kept, the bytes held and the projected growth.
    Show,
    /// Scrape every exporter the stack declares every 30 seconds for as long as it runs,
    /// keeping what it reads, and answer the services that reach lemonfiber; what
    /// `hosting install metrics` keeps running.
    Scrape,
    /// Write every dashboard again from the stack's definition, putting back what was
    /// changed by hand, hand them to the renderer, and prove the pipeline.
    Regenerate,
    /// Prove the pipeline: every service answering, every series it declares held, every
    /// panel drawing something and the renderer holding the dashboards generated.
    Prove,
}

/// What to do with playback statistics.
#[derive(Debug, Clone, Copy, Subcommand)]
pub enum PlaybackStatsCommand {
    /// Show where playback statistics stand, whether the recorder is hosted, the backfill,
    /// the days kept and each day's totals, naming nobody and no title.
    Show,
    /// Ask the recorder to backfill from the media server's playback reporting at its next
    /// wake, answering at once.
    Backfill,
    /// Prove the record: the play recorded last read back and held against what the media
    /// server said of it.
    Prove,
    /// Delete the viewing history kept of every member, for good.
    ///
    /// Each day's totals stay, and whether history is kept from here on is not changed. It
    /// only says how many plays would go until `--confirm`. What the media server keeps of its
    /// own is not touched, nor is a backup made before. A title playing meanwhile, and the next
    /// one in its session where that runs exactly as long, count as one play.
    Forget {
        /// Go ahead and delete it, having seen how many plays would go.
        #[arg(long)]
        confirm: bool,
    },
    /// Record what the media server plays, waking every 30 seconds for as long as it runs;
    /// what `hosting install playback` keeps running.
    Record,
}

/// What to do with cross-seeding.
#[derive(Debug, Clone, Copy, Subcommand)]
pub enum CrossSeedCommand {
    /// Show where cross-seeding stands, the last pass, what it matched, whether the torrent
    /// client takes its credential, and the proof of its wiring.
    Show,
    /// Start a pass, answering at once; with --dry-run, a pass that adds nothing.
    Search,
    /// Prove the wiring: the tool's credentials, an item the torrent client holds searched
    /// for, and a file linked from where it is. Where the client holds nothing, with a small
    /// file of lemonfiber's own, removed again.
    Prove,
}

/// What to do with announce-driven grabbing.
#[derive(Debug, Subcommand)]
pub enum AnnounceCommand {
    /// Show where announce-driven grabbing stands, each channel, each filter, each match
    /// held, the lines left unparsed, and the proof of its wiring.
    Show,
    /// Read the filters again.
    Reload,
    /// Decide an announce line against the filters, grabbing nothing.
    Replay {
        /// The announce line, as the channel delivered it.
        line: String,
        /// The tracker it was announced on.
        #[arg(long)]
        tracker: String,
        /// The one filter to hold it against, rather than every filter.
        #[arg(long)]
        filter: Option<String>,
    },
    /// Show, make, change, switch or remove the filters lemonfiber keeps.
    #[command(subcommand)]
    Filter(Box<FilterCommand>),
    /// Prove the wiring: each destination's credential, and the line a filter last matched,
    /// replayed.
    Prove,
}
