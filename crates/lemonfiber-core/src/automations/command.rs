//! What an automation command asks for.

/// What an automation command asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Automating {
    /// List each automation this stack runs beside its services, with whether it works.
    List,
    /// Show cross-seeding, start a pass, or prove its wiring.
    CrossSeed(CrossSeedAction),
    /// Show announce-driven grabbing, reload its filters, replay a line, or prove its
    /// wiring.
    Announce(AnnounceAction),
    /// Show whether the record of viewing works, ask for a backfill, prove it, or record.
    PlaybackStats(super::PlaybackStatsAction),
    /// Show library cleanup, draw a plan, apply one, or prove it.
    Cleanup(super::CleanupAction),
    /// Show where the metrics pipeline stands, or scrape.
    Metrics(super::MetricsAction),
    /// A member's own viewing history, read or hidden.
    Watched(WatchedAction),
}

/// What a member asks of their own viewing history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchedAction {
    /// Their viewing history.
    Show {
        /// The member, by the account the media server files them under.
        member: String,
    },
    /// Hide it, or show it again.
    Hide {
        /// The member, by the account the media server files them under.
        member: String,
        /// Whether it is to be hidden.
        hidden: bool,
    },
}

/// What a cross-seed command asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossSeedAction {
    /// Show where cross-seeding stands, the last pass, what it matched, the credentials and
    /// the proof of its wiring.
    Show,
    /// Start a pass, answering at once; on a rehearsal, a pass that adds nothing.
    Search,
    /// Prove the wiring: the tool's credentials, an item the client holds searched for, and a
    /// file linked from where it is.
    Prove,
}

/// What an announce command asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnnounceAction {
    /// Show where announce-driven grabbing stands, each channel, each filter, each match
    /// held, the lines left unparsed and the proof of its wiring.
    Show,
    /// Read the filters again.
    Reload,
    /// Decide an announce line against the filters, grabbing nothing.
    Replay {
        /// The line, as the channel delivered it.
        line: String,
        /// The tracker it was announced on.
        tracker: String,
        /// The one filter to hold it against, or every filter where absent.
        filter: Option<String>,
    },
    /// Make, change, switch or remove a filter lemonfiber keeps.
    Filter(super::FilterAction),
    /// Prove the wiring: the destinations' credentials, and a known announce line of each
    /// tracker caught by a filter of the test's own.
    Prove,
}
