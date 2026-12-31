//! What dispatching produced, and how it is written down.
//!
//! Its own file because it answers a different question from the module beside it:
//! `app.rs` is how a command is carried out, and this is what one comes back as. The
//! two move for different reasons — a new command adds an arm there, a new kind of
//! answer adds a variant here.
//!
//! The variants are tagged by name rather than told apart by which field is present,
//! because a surface that is not in this process reads them back.

pub(crate) mod unquoted;

use crate::glossary::{Term, Vocabulary};
use crate::stack::closure::Plan;

use super::{archives, backup, repair, restore, support, update};

use crate::model::{
    kind::{self, Kind},
    AdoptReport, AlertReport, BesideReport, ConfigReport, DoctorReport, Envelope, FormsReport,
    FrontDoorReport, HistoryReport, HostingReport, HouseholdReport, ImportReport, LifecycleReport,
    MigrationReport, MusicReport, QualityReport, ReplaceReport, ResetReport, StatusReport,
    StuckReport, SupervisionReport, TraceReport, UpgradeReport, VersionReport, WalkthroughReport,
    WizardReport,
};

/// Declares [`Outcome`] from one list: each variant, the payload it carries and the
/// `kind` its envelope is written under.
///
/// The enum, the kind each variant is written under, how it serialises and the
/// contract's shape for each are all generated from that list, so a new answer is one
/// line here rather than an arm in four tables that have to agree.
macro_rules! kind_of {
    ($payload:ident, carried) => {
        $payload.kind()
    };
    ($payload:ident, $kind:ident) => {
        kind::$kind
    };
}

macro_rules! schemas_of {
    ($each:ident, $payload:ty, carried) => {
        <$payload>::schemas(&mut $each)
    };
    ($each:ident, $payload:ty, $kind:ident) => {
        $each(kind::$kind, schemars::schema_for!(Envelope<$payload>))
    };
}

#[cfg(test)]
macro_rules! listed {
    (carried) => {
        None
    };
    ($kind:ident) => {
        Some(kind::$kind)
    };
}

macro_rules! outcomes {
    ($($(#[doc = $doc:literal])* $variant:ident($payload:ty) => $kind:ident $([$said:ident])?,)*) => {
        /// What dispatching produced.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum Outcome {
            $($(#[doc = $doc])* $variant($payload),)*
        }

        impl Outcome {
            /// The kind this outcome is written under.
            #[must_use]
            pub const fn kind(&self) -> Kind {
                match self {
                    $(Self::$variant(_payload) => kind_of!(_payload, $kind),)*
                }
            }

            /// The same outcome, saying in its own field that the run was a rehearsal.
            ///
            /// Said here, once, rather than by each handler that builds a report: a
            /// report is often built by a function that never sees the run, and a field
            /// each of them had to remember is a field one of them would leave saying
            /// the real run happened. It only ever says yes, so a report that already
            /// says it changed nothing for a reason of its own keeps saying so.
            #[must_use]
            pub fn said_as_a_rehearsal(mut self) -> Self {
                match &mut self {
                    $($(Self::$variant(report) => {
                        let _ = stringify!($said);
                        report.rehearsed = true.into();
                    })?)*
                    _ => {}
                }
                self
            }

            /// The same outcome, saying in its own field that it is no rehearsal's report.
            #[must_use]
            pub fn said_as_a_reading(mut self) -> Self {
                match &mut self {
                    $($(Self::$variant(report) => {
                        let _ = stringify!($said);
                        report.rehearsed = false.into();
                    })?)*
                    _ => {}
                }
                self
            }

            /// The schema of the envelope carrying each kind of outcome, handed to
            /// `each` one kind at a time.
            pub fn schemas(mut each: impl FnMut(Kind, schemars::Schema)) {
                $(schemas_of!(each, $payload, $kind);)*
            }
        }

        /// Every kind an outcome is written under that says, when it was asked for as
        /// a rehearsal, that it was one: the entries marked `[rehearsed]` below.
        #[cfg(test)]
        pub(crate) const LISTED: &[Option<Kind>] = &[$(listed!($kind),)*];

        #[cfg(test)]
        pub(crate) const SAID_AS_A_REHEARSAL: &[Kind] = &[$($({
            let _ = stringify!($said);
            kind::$kind
        },)?)*];

        impl serde::Serialize for Outcome {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                match self {
                    $(Self::$variant(payload) => payload.serialize(serializer),)*
                }
            }
        }
    };
}

impl From<LifecycleReport> for Outcome {
    fn from(report: LifecycleReport) -> Self {
        Self::Lifecycle(Box::new(report))
    }
}

impl From<update::Report> for Outcome {
    fn from(report: update::Report) -> Self {
        Self::Update(Box::new(report))
    }
}

outcomes! {
    /// The answer to [`Command::Version`](super::Command::Version).
    Version(VersionReport) => VERSION,
    /// The answer to [`Command::Forms`](super::Command::Forms).
    Forms(FormsReport) => FORMS,
    /// The answer to [`Command::Preview`](super::Command::Preview).
    Preview(Plan) => PREVIEW,
    /// What a lifecycle command did, or would have done.
    Lifecycle(Box<LifecycleReport>) => LIFECYCLE [rehearsed],
    /// The answer to a configuration command.
    Config(ConfigReport) => CONFIG [rehearsed],
    /// The quality choice, what it means, and what a command did with it.
    Quality(QualityReport) => QUALITY [rehearsed],
    /// The subtitle finder, and what a subtitles command did with it.
    Subtitles(crate::model::SubtitlesReport) => SUBTITLES [rehearsed],
    /// Cross-seeding, and what a cross-seed command did with it.
    CrossSeed(crate::model::CrossSeedReport) => CROSS_SEED [rehearsed],
    /// Announce-driven grabbing, and what an announce command did with it.
    Announce(crate::model::AnnounceReport) => ANNOUNCE [rehearsed],
    /// Whether the record of viewing works, and what a playback-stats command did with it.
    PlaybackStats(crate::model::PlaybackStatsReport) => PLAYBACK_STATS [rehearsed],
    /// Where library cleanup stands, and what a cleanup command did.
    Cleanup(Box<crate::model::CleanupReport>) => CLEANUP [rehearsed],
    /// Where the metrics pipeline stands, and what a metrics command did with it.
    Metrics(crate::model::MetricsReport) => METRICS [rehearsed],
    /// One dashboard of the metrics pipeline, its panels drawn over a range.
    MetricsDashboard(Box<crate::model::MetricsDashboard>) => METRICS_DASHBOARD,
    /// A member's own viewing history, and what hiding or showing it did.
    ViewingHistory(crate::model::ViewingHistoryReport) => VIEWING_HISTORY [rehearsed],
    /// The household's subtitle languages, by name alone.
    SubtitleLanguages(crate::model::SubtitleLanguagesReport) => SUBTITLE_LANGUAGES,
    /// What the operator is told about, and what changing it came to.
    Alerts(AlertReport) => ALERTS [rehearsed],
    /// Everything lemonfiber changed, and how far each could be put back.
    History(HistoryReport) => HISTORY,
    /// What is already on this machine, before anything is proposed.
    Migration(MigrationReport) => MIGRATION,
    /// What adopting a setup already here came to, or would come to.
    Adoption(AdoptReport) => ADOPTION [rehearsed],
    /// What standing beside a setup already here came to, or would come to.
    Beside(BesideReport) => BESIDE [rehearsed],
    /// What standing in place of a setup already here came to, or would come to.
    Replacement(ReplaceReport) => REPLACEMENT [rehearsed],
    /// What copying an operator's own records across came to, or would come to.
    Import(ImportReport) => IMPORT [rehearsed],
    /// What upgrading existing content did, or would do, and its stated cost.
    Upgrade(UpgradeReport) => UPGRADE [rehearsed],
    /// The music format chosen, and what became of applying it.
    Music(MusicReport) => MUSIC [rehearsed],
    /// Where one item is in the pipeline.
    Trace(TraceReport) => TRACE,
    /// What the household asked for, member by member.
    Household(HouseholdReport) => HOUSEHOLD [rehearsed],
    /// What one member can watch, as the media server answers it for them.
    Held(crate::model::HeldReport) => HELD [rehearsed],
    /// What the media server is playing now, for everybody or for one member.
    Playing(crate::model::PlayingReport) => PLAYING,
    /// One title, as a member may see it, with where it is served.
    Title(crate::model::TitleReport) => TITLE [rehearsed],
    /// What a member was part-way through, and how far.
    PartWay(crate::model::PartWayReport) => PART_WAY [rehearsed],
    /// A device granted to play on a member's own account.
    Granted(crate::model::GrantReport) => GRANT [rehearsed],
    /// How far a member got, as the media server now holds it.
    Watched(crate::model::WatchedReport) => WATCHED [rehearsed],
    /// The live TV channels a member may watch, each with the programme on it now.
    Channels(crate::model::ChannelsReport) => CHANNELS [rehearsed],
    /// The live TV guide a member may watch: each channel's programmes from now.
    Guide(crate::model::GuideReport) => GUIDE [rehearsed],
    /// A channel's live stream opened for a member, on passes.
    Tuned(crate::model::TunedReport) => TUNED [rehearsed],
    /// Where a title plays from in a member's browser, on a pass.
    Play(crate::model::PlayReport) => PLAY [rehearsed],
    /// What a member's flag of a subtitle came to.
    SubtitleFlagged(crate::model::SubtitleFlagReport) => SUBTITLE_FLAG [rehearsed],
    /// What a member's approval of the code another device shows came to.
    Approved(crate::model::ApprovalReport) => APPROVAL [rehearsed],
    /// A member's grant to play renewed, and until when it holds.
    Renewed(crate::screening::Renewed) => RENEWED [rehearsed],
    /// One page of what a member's search for a title found, under their limits.
    Askable(crate::model::AskableReport) => ASKABLE,
    /// Which kinds a member may ask for now.
    AskableKinds(crate::model::AskableKindsReport) => ASKABLE_KINDS,
    /// What asking for a title on a member's behalf came to.
    Asked(crate::model::AskedReport) => ASKED [rehearsed],
    /// What this machine keeps running for lemonfiber, and what a change to it did.
    Hosting(HostingReport) => HOSTING [rehearsed],
    /// The one address to hand somebody who lives here.
    FrontDoor(FrontDoorReport) => FRONT_DOOR,
    /// How the stack runs without lemonfiber.
    Stack(crate::model::StackReport) => STACK,
    /// What setup settled, and whether this stack is set up.
    Settled(crate::model::SettledReport) => SETTLED,
    /// What a surface can mark as new.
    News(crate::news::News) => NEWS_ITEMS,
    /// The items whose downloads are stuck, each linkable to its trace.
    Stuck(StuckReport) => STUCK,
    /// Each automation the stack runs, with whether it works.
    Automations(crate::model::AutomationsReport) => AUTOMATIONS,
    /// When this machine last started, and what the run after it came to.
    Boot(crate::model::BootReport) => BOOT,
    /// What one minute's look at a run-and-exit service came to.
    Ran(crate::model::RunReport) => RAN [rehearsed],
    /// What the outside watcher sees, beside what each of its monitors covers.
    Watcher(crate::model::WatcherReport) => WATCHER,
    /// The backup or restore running on this machine now, or none.
    Copying(crate::copying::Copying) => COPYING,
    /// What the download queue holds that is wedged, and what the newest runs did to it.
    Queue(crate::model::QueueHealth) => QUEUE [rehearsed],
    /// What one of this product's words means.
    Word(Term) => WORD,
    /// Every word this product explains.
    Glossary(Vocabulary) => GLOSSARY,
    /// Which app to use on which device.
    Clients(crate::clients::Guidance) => CLIENTS,
    /// An account offered to somebody in the house.
    Invitation(crate::model::Invitation) => INVITATION [rehearsed],
    /// Another administrator of the media server given a new password, shown this once.
    AdministratorReset(crate::model::AdministratorReset) => ADMINISTRATOR_RESET [rehearsed],
    /// Where handing somebody's device the way onto the stack stands.
    Handoff(crate::model::Handoff) => HANDOFF [rehearsed],
    /// What a phone is handed to pair with this stack.
    Pairing(crate::companion::Pairing) => PAIRING,
    /// What replacing the certificate a paired phone pins came to, or would cost.
    Certificate(crate::companion::Replacement) => CERTIFICATE [rehearsed],
    /// A key minted, with its secret, shown this once.
    Minted(crate::keys::Minted) => MINTED_KEY,
    /// A key minted as a claim: the link that collects it, shown this once.
    KeyClaim(crate::keys::Claimed) => KEY_CLAIM,
    /// Every key this machine has minted, and what became of a revoke.
    Keys(crate::keys::Listing) => KEYS [rehearsed],
    /// A device key registered.
    DeviceKey(crate::device_keys::Registered) => DEVICE_KEY,
    /// Every device key this machine has registered, and what became of a revoke.
    DeviceKeys(crate::device_keys::Listing) => DEVICE_KEYS [rehearsed],
    /// Authenticator metadata imported, and the device keys it revoked.
    DeviceKeyMetadata(crate::device_keys::Imported) => DEVICE_KEY_METADATA [rehearsed],
    /// A push endpoint registered.
    PushEndpoint(crate::push::Registered) => PUSH_ENDPOINT [rehearsed],
    /// Every push endpoint, and what became of a removal.
    PushEndpoints(crate::push::Listing) => PUSH_ENDPOINTS [rehearsed],
    /// The public half of the key every wake is signed with.
    PushKey(crate::push::PushKey) => PUSH_KEY,
    /// What one wake was sent to say.
    Wake(crate::push::Wake) => WAKE,
    /// Where a message goes: every back-end alerts are delivered to.
    Notify(crate::model::NotifyReport) => NOTIFY [rehearsed],
    /// The ways a member may be told that something they asked for is ready.
    NotifyMine(crate::model::NotifyMineReport) => NOTIFY_MINE [rehearsed],
    /// What was chosen for somebody the last restore brought back, or what follows from it.
    HouseholdChoice(crate::model::HouseholdChoice) => HOUSEHOLD_CHOICE [rehearsed],
    /// Somebody taken out of the household, or what taking them would cost.
    Removal(crate::model::HouseholdRemoval) => REMOVAL [rehearsed],
    /// What each service in this stack is for, and what became of the ones that went.
    Catalogue(crate::model::CatalogueReport) => CATALOGUE,
    /// What this stack wires to what, and what nothing fills.
    Wiring(crate::model::WiringReport) => WIRING,
    /// A change of which service fills a capability, and what it costs.
    Substitution(crate::model::SubstitutionReport) => SUBSTITUTION [rehearsed],
    /// Every setting and secret the services read, and what changing a setting came to.
    Settings(crate::model::SettingsReport) => SETTINGS [rehearsed],
    /// Everything that leaves this machine, and what refusing each of them costs.
    Outbound(crate::outbound::Leaving) => OUTBOUND,
    /// Every plugin installed on this machine, and what installing one came to.
    Plugins(crate::plugin::Installs) => PLUGINS [rehearsed],
    /// What setting the web interface's password came to.
    Password(super::password::PasswordReport) => PASSWORD,
    /// What the plugin catalogue offers to install, or why it was not read.
    PluginCatalogue(crate::model::PluginCatalogueReport) => PLUGIN_CATALOGUE,
    /// What a plugin's source claims, held to what this build publishes.
    PluginClaims(crate::plugin::Claimed) => PLUGIN_CLAIMS,
    /// What a plugin's conformance recordings come to against the contracts it speaks.
    PluginConformance(crate::plugin::Conformed) => PLUGIN_CONFORMANCE,
    /// What anybody has said about the images a plugin pins.
    PluginProvenance(crate::plugin::Vouched) => PLUGIN_PROVENANCE,
    /// Each run proof of a plugin, run and recorded.
    PluginRecording(crate::plugin::Recorded) => PLUGIN_RECORDING,
    /// Where every service in this stack comes from, and under what licence.
    Provenance(crate::model::ProvenanceReport) => PROVENANCE,
    /// Every credential this stack holds, and what became of acting on one.
    Credentials(crate::credential::Inventory) => CREDENTIALS [rehearsed],
    /// Everything this machine keeps of lemonfiber's, and what became of it.
    Stored(crate::stored::Stored) => STORED [rehearsed],
    /// Where this copy of lemonfiber stands, and what moving it would come to.
    SelfUpdate(crate::model::UpdateReport) => SELF_UPDATE,
    /// Where the disk stands, where the room went, and what could be got back.
    Space(crate::space::Reckoning) => SPACE [rehearsed],
    /// What letting one completed download go would cost, and what became of it.
    StopSeeding(crate::space::Letting) => STOP_SEEDING [rehearsed],
    /// How the line is shared, what that costs, and whether the clients keep to it.
    Bandwidth(crate::bandwidth::Sharing) => BANDWIDTH [rehearsed],
    /// What pausing or resuming every download client came to, client by client.
    Pausing(crate::bandwidth::Pauses) => PAUSING [rehearsed],
    /// What each service is doing.
    Status(StatusReport) => STATUS,
    /// What the diagnostic checks found.
    Doctor(DoctorReport) => DOCTOR [rehearsed],
    /// What could be put right, and what became of the ones agreed to.
    Repair(repair::Report) => REPAIR [rehearsed],
    /// What putting back the last repair came to.
    Undo(repair::Reversal) => UNDO [rehearsed],
    /// What seeding wired, and what it left for a re-run.
    Seed(crate::seed::Report) => SEED [rehearsed],
    /// What a full reset did, or would do — the operator edits reverted to lemonfiber's.
    Reset(ResetReport) => RESET [rehearsed],
    /// What taking lemonfiber off this machine would come to, or came to.
    Uninstall(crate::uninstall::Uninstall) => UNINSTALL [rehearsed],
    /// Where setup stands, and what it is still asking for.
    Wizard(WizardReport) => WIZARD [rehearsed],
    /// What moving the stack onto this build's pins would change, or came to.
    Update(Box<update::Report>) => UPDATE [rehearsed],
    /// Where a backup archive was written, and what it covers.
    Backup(backup::Report) => BACKUP [rehearsed],
    /// What a support bundle would hold, or where one went.
    Bundle(support::Bundle) => BUNDLE [rehearsed],
    /// The backup archives this machine has kept.
    Archives(archives::Listing) => ARCHIVES,
    /// What a restore would overwrite, or what it put back.
    Restore(Box<restore::Restoration>) => RESTORE [rehearsed],
    /// How a guard ended, and whether it got the services stopped.
    Watch(SupervisionReport) => WATCH [rehearsed],
    /// What one hourly wake learned of the line and of the newest lemonfiber.
    Upkeep(super::upkeep::UpkeepReport) => UPKEEP [rehearsed],
    /// How far a walk got, and what it proved.
    Walkthrough(WalkthroughReport) => WALKTHROUGH,
    /// Whether a walkthrough is worth offering this stack, and which one.
    WalkthroughOffer(crate::walkthrough::Why) => WALKTHROUGH_OFFER,
    /// What a surface asked of the core for itself, and the bytes it hands over as
    /// they are.
    Surfaced(super::surfacing::Answer) => carried,
    /// Who comes in through the web API, each answer under its own kind.
    Admitting(super::admitting::Answer) => carried,
    /// What reading the services' logs came to.
    Logs(super::engine::LogsReport) => LOGS,
    /// What is still coming down inside the forms a teardown would stop.
    InFlight(super::engine::InFlightReport) => IN_FLIGHT,
    /// How the web surface is served: the certificate it presents and the name it answers to.
    Served(crate::companion::served::ServedReport) => SERVED,
}

impl Outcome {
    /// The bytes this outcome carries, for a surface handing them over as they are.
    ///
    /// # Errors
    ///
    /// Where it carries a report rather than bytes, which no read handing bytes over
    /// is answered with.
    pub fn octets(self) -> Result<crate::model::Octets, Box<crate::error::Problem>> {
        match self {
            Self::Surfaced(super::surfacing::Answer::Octets(octets)) => Ok(octets),
            other => Err(Box::new(not_octets(other.kind()))),
        }
    }

    /// The answer to a query of the metrics store this outcome carries.
    ///
    /// # Errors
    ///
    /// Where it carries anything else, which no query of the store is answered with.
    pub fn queried(self) -> Result<super::surfacing::Queried, Box<crate::error::Problem>> {
        match self {
            Self::Surfaced(super::surfacing::Answer::Queried(queried)) => Ok(queried),
            other => Err(Box::new(not_octets(other.kind()))),
        }
    }

    /// This outcome in the envelope every surface writes it in.
    #[must_use]
    pub fn envelope(self) -> Envelope<Self> {
        Envelope::new(self.kind(), self)
    }
}

fn not_octets(answered: Kind) -> crate::error::Problem {
    crate::error::Problem::new(
        crate::error::codes::read::NO_SUCH_READ,
        "This read does not answer with bytes",
        "It answered with a report, which is read under its own kind rather than handed over \
         as a file.",
        crate::error::Remedy::new("Ask the read that answers with this report instead"),
    )
    .with_detail(format!("it answered under {answered}"))
}

#[cfg(test)]
mod tests;
