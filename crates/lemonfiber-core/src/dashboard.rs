//! One screen's worth of "what is my stack doing right now?", assembled rather
//! than fetched.
//!
//! The value of a dashboard is the fragments no single service can give: that the
//! download client's traffic is genuinely leaving through the tunnel, that imports
//! are hardlinking rather than copying, that the disk will fill before the queue
//! drains. This module is the shape of that screen and the rules that keep it
//! honest — nothing here reaches a daemon or an API. The surface gathers each
//! source through the ports and hands the pieces in; this decides what they add up
//! to and, above all, how they read when a source falls silent.
//!
//! Three distinctions are load-bearing. A figure that is current, one that is the
//! last thing a now-silent source said, and one that was never measured are three
//! different things ([`Reading`]) — "0 B/s" and "unknown" mean opposite things to
//! someone deciding whether a download is stuck. A panel that is live and one whose
//! source could not be reached are two different things ([`Panel`]), so one dead
//! source marks its own region and leaves the rest of the screen alone. And every
//! duration is computed from one clock and never runs backwards, since a host and a
//! container disagreeing about the time must not render as a negative countdown.

pub(crate) mod pace;
pub mod run;

use std::time::Duration;

use serde::Serialize;

/// How often a surface showing this screen gathers it afresh.
///
/// One second, which is what an operator reads as live. Here rather than on each
/// surface because it is a promise about the screen and not about the renderer:
/// a figure that is a second old in a terminal must not be a minute old in a
/// browser, and the two agreeing is the whole of what makes them one dashboard.
///
/// It was stated in both places before, each saying it was the other's — which is
/// a sentence claiming a parity that nothing was holding, and the kind of claim
/// that goes on reading true for exactly as long as nobody tunes either number.
///
/// A surface may take longer than this and must not take less: gathering again
/// only once the last gather finished is what keeps a stack that answers in three
/// seconds refreshing every three, rather than queueing work it will never catch
/// up on. This is the floor and the intent, not a deadline.
///
/// It is how often the screen is refreshed, not how often every source behind it is
/// asked: the panels whose figures move over minutes are read at a pace of their own
/// and carried forward between readings (see [`pace`]).
pub const TICK: Duration = Duration::from_secs(1);

use crate::docker::Service;
use crate::health::{Reach, Summary};

/// A figure a source reports, kept apart from the two ways it can be missing.
///
/// Zero is a value a source gave; stale is the last value a source that has since
/// gone quiet gave; unknown is a source that never answered at all. Collapsing any
/// two of them sends an operator after the wrong problem — a stalled download and
/// a dashboard that simply stopped polling look identical only if the code lets
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case", tag = "reading", content = "value")]
#[schemars(rename = "DashboardReading")]
pub enum Reading<T> {
    /// The source answered this refresh with a value — which may legitimately be
    /// zero.
    Known(T),
    /// The source did not answer this refresh; this is the last value it gave.
    Stale(T),
    /// The source has never answered, so nothing can be said about it.
    Unknown,
}

impl<T> Reading<T> {
    /// Whether this reading is current — a `Known`, however small its value.
    #[must_use]
    pub const fn is_current(&self) -> bool {
        matches!(self, Self::Known(_))
    }

    /// The value, whether current or stale, or `None` where nothing was ever read.
    #[must_use]
    pub const fn value(&self) -> Option<&T> {
        match self {
            Self::Known(value) | Self::Stale(value) => Some(value),
            Self::Unknown => None,
        }
    }
}

impl<T: Clone> Reading<T> {
    /// This reading, or the last value a now-quiet source gave, marked stale.
    ///
    /// The middle state exists for exactly this: a source that answered a moment
    /// ago and did not this time has told us something, and blanking its figure to
    /// `unknown` throws that away — while presenting it as current would be a lie.
    /// Carried forward until a fresh value arrives, since it remains the last thing
    /// the source actually said.
    #[must_use]
    pub(crate) fn or_stale(self, previous: Option<&Self>) -> Self {
        match self {
            Self::Known(value) => Self::Known(value),
            Self::Stale(_) | Self::Unknown => match previous.and_then(Self::value) {
                Some(last) => Self::Stale(last.clone()),
                None => Self::Unknown,
            },
        }
    }
}

/// A panel's content, the reason its source could not fill it, or that its source
/// is still being read.
///
/// The difference between "this panel is up to date" and "this panel's source is
/// unreachable" is the whole of degrading honestly: an unavailable panel says so,
/// in its own words, rather than showing stale data as current or blank data as
/// zero — and the panels beside it stay live. A pending panel is neither: its source
/// has not answered within the first wave of a gather, and the second fills it in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case", tag = "panel", content = "data")]
#[schemars(rename = "Panel{T}")]
pub enum Panel<T> {
    /// The source answered; here is the panel.
    Ready(T),
    /// The source could not be reached, for this stated reason.
    Unavailable {
        /// Why the panel could not be filled, in the operator's terms.
        reason: String,
    },
    /// The source has not answered yet; a snapshot that follows fills the panel.
    Pending,
}

impl<T> Panel<T> {
    /// A panel whose source could not be reached.
    #[must_use]
    pub fn unavailable(reason: impl Into<String>) -> Self {
        Self::Unavailable {
            reason: reason.into(),
        }
    }

    /// Whether the panel could be filled.
    #[must_use]
    pub const fn is_available(&self) -> bool {
        matches!(self, Self::Ready(_))
    }

    /// Whether the panel's source could not be reached, which a pending panel's
    /// has not yet been found to be.
    #[must_use]
    pub const fn is_unavailable(&self) -> bool {
        matches!(self, Self::Unavailable { .. })
    }
}

/// Which protocol a transfer is moving over, since the same download reads
/// differently on each — a Usenet download has no peers, a torrent has no server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "DashboardProtocol")]
pub enum Protocol {
    /// A Usenet download.
    Usenet,
    /// A torrent download.
    Torrent,
}

/// One active download, as the dashboard shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Transfer {
    /// What is being downloaded.
    pub name: String,
    /// How it is being downloaded.
    pub protocol: Protocol,
    /// How far along, as a percentage from zero to a hundred.
    pub progress: u8,
    /// The current speed in bytes per second — a [`Reading`], because a genuine
    /// zero (stalled) and a source that has gone quiet mean opposite things here,
    /// and this is the very figure that difference is about.
    pub speed: Reading<u64>,
    /// The time left, or `None` where it is stalled and there is none to give.
    pub eta: Option<Duration>,
}

/// One curator's queue, and how much of it is stuck.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Queue {
    /// The service whose queue this is.
    pub service: String,
    /// How many items are queued.
    pub depth: usize,
    /// How many of them are stuck rather than progressing.
    pub stuck: usize,
}

/// Whether imports are hardlinking or copying — the difference between an import
/// that is free and one that doubles the disk it uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Hardlink {
    /// Imports hardlink, as they should.
    Linking,
    /// Imports copy, doubling space and slowing every import.
    Copying,
    /// It could not be established which.
    Unknown,
}

/// One download client, and whether it is paused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Downloader {
    /// The client, by the name the stack knows it under.
    pub client: String,
    /// Whether it is paused, as the client reads it back.
    pub state: Fetching,
}

/// Whether a download client is fetching, as it reads it back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "DownloaderState")]
pub enum Fetching {
    /// It said it is paused.
    Paused,
    /// It said it is fetching.
    Fetching,
    /// It could not be asked, which is a different thing from either.
    Unknown,
}

/// The storage picture: what is free, when it runs out, and whether imports link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Storage {
    /// Bytes free on the data volume — a [`Reading`], since a volume that could
    /// not be read this refresh must not render as zero free.
    pub free: Reading<u64>,
    /// Bytes free on the volume the services keep their configuration and databases
    /// on, which fills apart from the data volume where the two are different disks
    /// and stops every service when it does. A [`Reading`] for the same reason.
    pub config_free: Reading<u64>,
    /// The time until the disk fills at the current rate of the queue draining
    /// onto it, or `None` where it is not projected to fill.
    pub exhaustion: Option<Duration>,
    /// Whether imports are linking or copying.
    pub hardlink: Hardlink,
}

/// What the VPN is doing, and whether the download client is actually behind it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Vpn {
    /// The tunnel's exit address as the outside world sees it.
    pub exit_ip: String,
    /// The country that address is in.
    pub country: String,
    /// The port the provider forwards, where forwarding is on.
    pub forwarded_port: Option<u16>,
    /// Whether the download client's own egress address matches the tunnel's —
    /// the one thing that proves traffic is genuinely leaving through it.
    pub egress_matches: bool,
    /// Why the egress guard could not be asked whether its tunnel is up, where it could
    /// not: the exit above was then read without its answer.
    pub guard_unasked: Option<String>,
}

/// How the screen itself is doing, which is a different question from how the
/// stack is doing.
///
/// The stack's own verdict is [`crate::health::Standing`]; this is only whether the
/// picture can be trusted to be current. Kept apart because they disagree in both
/// directions: a healthy stack can be shown through half-failing telemetry, and a
/// perfectly refreshing screen can be reporting a stack that is on fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Telemetry {
    /// Telemetry is current and refreshing normally.
    Live,
    /// Some sources are unavailable; their panels are marked.
    Degraded,
    /// The engine cannot be reached, though the CLI path may still work.
    Disconnected,
    /// Configured, but nothing is running.
    NoStack,
    /// No configuration; setup is offered instead.
    Unconfigured,
}

impl Telemetry {
    /// Read how the screen is doing from how far the surface reached and whether
    /// any panel's source was down.
    ///
    /// Ordered by how much is wrong: no configuration outranks everything, then an
    /// unreachable engine (telemetry is off but control may not be), then a stack
    /// that is configured but idle, and only on a reachable stack does a down panel
    /// mark the screen degraded rather than live. The order matters — a disconnected
    /// engine must not be hidden behind a "degraded" that suggests the screen is
    /// merely incomplete.
    ///
    /// A stack that is still coming up reads live: the screen is refreshing fine,
    /// and what the operator should make of a half-started stack is the health
    /// summary's job to say, not this one's.
    #[must_use]
    pub const fn read(reach: Reach, any_panel_down: bool) -> Self {
        match reach {
            Reach::Unconfigured => Self::Unconfigured,
            Reach::Unreachable => Self::Disconnected,
            Reach::Stopped => Self::NoStack,
            Reach::Running | Reach::Starting if any_panel_down => Self::Degraded,
            Reach::Running | Reach::Starting => Self::Live,
        }
    }
}

/// Everything the dashboard shows at one moment.
///
/// Each source's panel is filled or marked unavailable on its own, so one dead
/// source degrades one region rather than the screen. The surface builds this from
/// what it gathered; the standing is read from the same facts so it cannot
/// disagree with the panels.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Snapshot {
    /// Whether the screen itself can be trusted to be current.
    pub telemetry: Telemetry,
    /// The one-line health summary — the same computation every other surface
    /// uses, so no two of them can grade the same stack differently.
    ///
    /// Always present, unlike the panels: a stack that could not be reached has a
    /// summary, and it says `unknown`. An absent summary would leave the operator
    /// to infer health from a blank space, which is the one reading this must never
    /// be open to.
    pub health: Summary,
    /// The VPN, or `None` where no VPN is configured and the panel is omitted
    /// rather than shown permanently red.
    pub vpn: Option<Panel<Vpn>>,
    /// The active transfers.
    pub transfers: Panel<Vec<Transfer>>,
    /// The per-service queues.
    pub queue: Panel<Vec<Queue>>,
    /// Every download client the stack runs, and whether each is paused.
    pub downloaders: Panel<Vec<Downloader>>,
    /// What in the pipeline has stopped, worst first — assessed across the
    /// download clients and the curators together, because the failure that matters
    /// most is invisible inside either.
    pub stuck: Vec<crate::queue::Stuck>,
    /// What the operator has been told, newest first: what is owed them where a
    /// channel is refusing, then what has already been said.
    pub alerts: Vec<crate::alert::Alert>,
    /// The storage picture.
    pub storage: Panel<Storage>,
    /// Every service and what it is doing.
    pub services: Panel<Vec<Service>>,
    /// Each run-and-exit service, with how its last run ended.
    pub scheduled: Vec<crate::model::ScheduledService>,
    /// The one address to hand somebody who lives here.
    ///
    /// On the screen rather than only behind a question, because the operator who
    /// needs it is not the one who thought to ask: they have just been asked "what
    /// do I open?" by somebody in the next room. Built from the same reading as the
    /// panels beside it, so the screen and `front-door` cannot name different doors.
    pub door: Panel<crate::model::FrontDoorReport>,
    /// What the household has asked for that is not moving.
    ///
    /// On the screen rather than only behind a question, for the reason the door
    /// beside it is: a request waiting on a decision or failed after one is waiting
    /// on the operator, and an operator who has to think to ask is one who finds out
    /// when somebody comes to complain.
    pub household: Panel<crate::model::HouseholdReport>,
}

/// The time to move `remaining` bytes at `speed` bytes per second.
///
/// A speed of zero yields no estimate rather than an infinite one: a stalled
/// download has no ETA, and rendering one as "∞" or as a wildly large number is
/// less honest than saying there is none.
#[must_use]
pub fn eta(remaining: u64, speed: u64) -> Option<Duration> {
    remaining.checked_div(speed).map(Duration::from_secs)
}

#[cfg(test)]
mod tests;
