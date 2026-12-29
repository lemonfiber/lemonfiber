//! The walk itself — which question comes next, and which apply at all.
//!
//! A step that does not apply to this machine is never reached, so an answer the wizard
//! would reject is never gathered.

use super::Answers;
#[cfg(doc)]
use super::Status;
use crate::config::{
    Protocols, DATA_ROOT_KEY, INDEXER_APIKEY_KEY, INDEXER_PROTOCOL_KEY, INDEXER_URL_KEY,
    MEDIA_SERVER_MODE_KEY, PGID_KEY, PROVIDER_HOST_KEY, PROVIDER_PASS_KEY, PROVIDER_PORT_KEY,
    PROVIDER_TLS_KEY, PROVIDER_USER_KEY, PUID_KEY, TORRENT_KEY, USENET_KEY, VPN_KEY,
};
use serde::{Deserialize, Serialize};

/// A step of setup, in the order the operator meets it.
///
/// Some steps only inform (they detect and state, and the operator acknowledges);
/// others ask a question whose answer the wizard records. The apply-and-onward
/// steps — writing config, pulling images, wiring services — are not modelled
/// here yet: they arrive with the features they drive, and this machine covers
/// the read-only phase that precedes them.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
#[schemars(rename = "WizardStep")]
pub enum Step {
    /// States what is about to happen and roughly how long it takes. Informs.
    #[default]
    Welcome,
    /// Detects the environment: OS, Docker, Compose, daemon reachability; and proposes
    /// the house's zone and locale from the host's, for the operator to confirm or
    /// change.
    Preflight,
    /// The account checklist derived from the protocol choice. Informs.
    Prerequisites,
    /// Usenet, torrents, both, or neither.
    Protocols,
    /// Whether a VPN carries the torrent traffic. Asked only where torrents were
    /// chosen, and after the checklist has explained what one is for.
    Vpn,
    /// Where downloads and the library are kept.
    DataLocation,
    /// The indexer credential, tested against the live service. Asked only where a
    /// download protocol was chosen.
    Credentials,
    /// Whether the indexer serves Usenet or torrents. Asked only where both were chosen
    /// and an indexer was given, since a stack downloading over one alone has its
    /// answer already.
    IndexerProtocol,
    /// The Usenet provider login, tested over NNTP. Asked only where Usenet was
    /// chosen.
    Provider,
    /// The user and group the containers run as. Asked only where it is visible.
    ServiceUser,
    /// Whether to run the media server, and if so how.
    Library,
    /// Whether others in the home will use it.
    Household,
    /// How much the operator wants to be told about — one question, three presets.
    Notifications,
    /// Whether lemonfiber brings the stack back when this machine starts.
    Autostart,
    /// Whether lemonfiber keeps watch in the background.
    Watch,
    /// The complete summary, before anything is written. Informs.
    Review,
}

impl Step {
    /// The steps in presentation order.
    pub(crate) const ORDER: [Self; 16] = [
        Self::Welcome,
        Self::Preflight,
        Self::Protocols,
        Self::Prerequisites,
        Self::Vpn,
        Self::DataLocation,
        Self::Credentials,
        Self::IndexerProtocol,
        Self::Provider,
        Self::ServiceUser,
        Self::Library,
        Self::Household,
        Self::Notifications,
        Self::Autostart,
        Self::Watch,
        Self::Review,
    ];

    /// This step's position in presentation order.
    ///
    /// A total match rather than a search through [`Self::ORDER`], so there is no
    /// "not found" case to handle for a value that is always one of the steps.
    pub(crate) const fn index(self) -> usize {
        match self {
            Self::Welcome => 0,
            Self::Preflight => 1,
            Self::Protocols => 2,
            Self::Prerequisites => 3,
            Self::Vpn => 4,
            Self::DataLocation => 5,
            Self::Credentials => 6,
            Self::IndexerProtocol => 7,
            Self::Provider => 8,
            Self::ServiceUser => 9,
            Self::Library => 10,
            Self::Household => 11,
            Self::Notifications => 12,
            Self::Autostart => 13,
            Self::Watch => 14,
            Self::Review => 15,
        }
    }

    /// What this step is called, in the words a surface puts to an operator.
    ///
    /// Here rather than in a surface because all three must call a step the same
    /// thing: an operator who reads "Where downloads and the library are kept" in a
    /// browser and something else in a terminal is being shown two products.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Welcome => "Welcome",
            Self::Preflight => "What this machine already has",
            Self::Prerequisites => "The accounts you will need",
            Self::Protocols => "How to fetch content",
            Self::Vpn => "Whether a VPN carries the torrents",
            Self::DataLocation => "Where downloads and the library are kept",
            Self::Credentials => "Your indexer",
            Self::IndexerProtocol => "Whether your indexer is for Usenet or torrents",
            Self::Provider => "Your Usenet provider",
            Self::ServiceUser => "The user the services run as",
            Self::Library => "How the library is served",
            Self::Household => "Whether others in the home will use it",
            Self::Notifications => "How much to be told about",
            Self::Autostart => "Whether to bring the stack back after a restart",
            Self::Watch => "Whether to keep watch in the background",
            Self::Review => "Review",
        }
    }

    /// Whether a machine set up for these protocols is asked this step at all.
    ///
    /// The four protocol-gated steps and nothing else: credentials are for the
    /// download services, so a library-only run has none to give; a Usenet provider
    /// is only for a Usenet run; only torrents expose the home address to peers,
    /// so only a torrent run has a tunnel worth asking about; and only a run over both
    /// leaves open which of them its indexer serves.
    ///
    /// Read by the walk to decide what to put next, and by reconfiguration to work
    /// out what adding a way of downloading newly asks for — one answer to "what
    /// does this protocol need", rather than the walk's answer and a second list
    /// beside it that could disagree.
    #[must_use]
    pub const fn wanted_by(self, protocols: Protocols) -> bool {
        match self {
            Self::Credentials => protocols.any(),
            Self::IndexerProtocol => protocols.usenet && protocols.torrent,
            Self::Provider => protocols.usenet,
            Self::Vpn => protocols.torrent,
            _ => true,
        }
    }

    /// The settings this step's answer is written to, where it is written to any.
    ///
    /// The keys alone — what goes in them is the plan's business. This is what a
    /// change to the protocols has to name: turning one on opens exactly the
    /// credentials its own steps carry, and naming them from here is what keeps that
    /// list from drifting from the questions setup actually asks.
    ///
    /// The tunnel's step names only whether a VPN carries the torrents. What it writes
    /// beside that are the egress guard's own settings and secrets, named by the manifest
    /// of whatever fills the guard rather than by this build, so no list of keys fixed
    /// here could hold them. What a torrent run has to go and obtain is a prerequisite
    /// rather than a credential, and is said as one.
    #[must_use]
    pub const fn settings(self) -> &'static [&'static str] {
        match self {
            Self::Protocols => &[USENET_KEY, TORRENT_KEY],
            Self::DataLocation => &[DATA_ROOT_KEY],
            Self::Credentials => &[INDEXER_URL_KEY, INDEXER_APIKEY_KEY],
            Self::IndexerProtocol => &[INDEXER_PROTOCOL_KEY],
            Self::Provider => &[
                PROVIDER_HOST_KEY,
                PROVIDER_PORT_KEY,
                PROVIDER_USER_KEY,
                PROVIDER_PASS_KEY,
                PROVIDER_TLS_KEY,
            ],
            Self::ServiceUser => &[PUID_KEY, PGID_KEY],
            Self::Library => &[MEDIA_SERVER_MODE_KEY],
            Self::Vpn => &[VPN_KEY],
            _ => &[],
        }
    }

    /// Whether this step asks a question, as opposed to only informing.
    ///
    /// The distinction is what the non-interactive guard reports on: an informing
    /// step needs no answer, so its absence in a piped run is not a blocker.
    #[must_use]
    pub(crate) const fn is_question(self) -> bool {
        matches!(
            self,
            Self::Preflight
                | Self::Protocols
                | Self::Vpn
                | Self::DataLocation
                | Self::Credentials
                | Self::IndexerProtocol
                | Self::Provider
                | Self::ServiceUser
                | Self::Library
                | Self::Household
                | Self::Notifications
                | Self::Autostart
                | Self::Watch
        )
    }
}

/// The steps a machine set up for `after` is asked that one set up for `before`
/// is not.
///
/// What adding a way of downloading opens, in the walk's own terms: the questions
/// setup would now put and no others. A reduction opens nothing, and comes back
/// empty rather than as the reverse list — what closing costs is what is *kept*,
/// which is a different sentence entirely.
#[must_use]
pub fn opened_by(before: Protocols, after: Protocols) -> Vec<Step> {
    Step::ORDER
        .into_iter()
        .filter(|step| step.wanted_by(after) && !step.wanted_by(before))
        .collect()
}

/// Which way `Wizard::neighbour` looks.
#[derive(Clone, Copy)]
pub enum Direction {
    /// Toward review.
    Forward,
    /// Toward welcome.
    Back,
}

/// Whether setup should be offered, given whether configuration already exists.
///
/// Offered exactly when there is nothing configured. Where configuration exists,
/// setup is not re-run — a surface directs the operator to reconfiguration
/// instead, so a working stack is never walked back to its first question.
#[must_use]
pub const fn offer_setup(configuration_present: bool) -> bool {
    !configuration_present
}

/// Where an in-flight or finished setup stands in its lifecycle.
///
/// The persisted marker a later run reads to tell answers still being gathered
/// from a half-written apply. Only these four are ever written: the two states a
/// run infers instead of storing — no setup at all, and an apply that stopped
/// mid-write — are read off the world rather than trusted from a file (see
/// [`Status`]).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    /// Still gathering answers. Resumable, and nothing has touched disk.
    #[default]
    InProgress,
    /// Every applicable question answered, awaiting the operator's confirmation.
    Reviewing,
    /// Writing configuration and starting services — the one non-atomic phase,
    /// and so the only marker whose persistence signals an interrupted run.
    Applying,
    /// Configuration written and valid.
    Applied,
}

/// The part of the wizard that survives quitting: the step reached and the
/// answers gathered.
///
/// Serialisable on its own, and everything a resumed run needs. The environment
/// is deliberately not part of it — it is detected fresh each run, never restored
/// from a file that may have moved machines.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Progress {
    /// The step the operator had reached.
    pub at: Step,
    /// What they had answered.
    pub answers: Answers,
    /// Where this setup stands in its lifecycle, so a later run can tell a
    /// half-written apply from answers still being gathered. Missing from
    /// progress files written before it was tracked, which read back as the
    /// gathering phase — the state those files were only ever left in.
    #[serde(default)]
    pub phase: Phase,
}

#[cfg(test)]
mod tests;
