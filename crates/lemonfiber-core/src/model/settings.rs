//! What the configuration surfaces answer with.
//!
//! One of the report families the machine-readable contract is made of; they live in
//! separate files and are re-exported as one, so `crate::model::X` reads the same as it
//! always did.

use std::collections::BTreeMap;

use serde::Serialize;

use super::SetUp;

/// What versions are in play: the binary, the stack it operates, and what changed.
///
/// The changelog is here rather than behind a request of its own because it answers
/// the second half of the same question. "Which version am I on" is asked by
/// somebody deciding whether to move, and what they need next is what the version
/// they are on actually brought — so every surface that already reaches this read
/// reaches both halves, and none of the three had to learn a new question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct VersionReport {
    /// The running binary's version.
    pub binary: String,
    /// The manifest schema generations this build reads.
    pub supported_schema: Vec<u32>,
    /// The version of the stack this build operates.
    pub stack: String,
    /// What the container engine reports, when it could be asked.
    pub compose: Option<String>,
    /// When the snapshot of Google's attestation status list this build carries was
    /// taken, which an Android device key's chain is checked against; nothing where it
    /// does not read.
    pub attestation_status: Option<crate::instant::Instant>,
    /// What this build's release changed, and every release there has been.
    pub changelog: crate::changelog::Notes,
}

/// One form the stack declares, as a listing shows it.
///
/// The manifest's own words rather than lemonfiber's: forms come from the stack, so a
/// stack of somebody's own names and describes them however it likes, and a listing that
/// paraphrased would be describing a different stack from the one being run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct FormReport {
    /// What to type to start it.
    pub id: String,
    /// What it is called.
    pub name: String,
    /// What it is for, in one line.
    pub description: String,
    /// Whether it can be started alongside another form.
    ///
    /// Worth saying in the listing rather than only when a combination is refused: an
    /// operator choosing between two forms is exactly who needs to know they are a choice.
    pub composable: bool,
}

/// Every form this stack declares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct FormsReport {
    /// The forms, in the order the stack declares them.
    pub forms: Vec<FormReport>,
}

/// One setting, as it is safe to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct SettingReport {
    /// The setting's name.
    pub key: String,
    /// Its value, or a note that it is set and withheld.
    pub value: String,
    /// Whether the value was withheld.
    pub secret: bool,
    /// Where the value came from, beside the value rather than behind a second
    /// request — reading a setting and reading what put it there are one act.
    pub origin: crate::origin::Origin,
}

impl SettingReport {
    /// One row, from a value already made safe to show and the origin established
    /// for it.
    ///
    /// Taken as an argument rather than worked out here, and there is deliberately no
    /// conversion that leaves it out: what is known about where a value came from
    /// differs by who is asking — a listing has the record to consult and a plan has
    /// not been written yet — and a default would answer for both by guessing.
    #[must_use]
    pub fn of(shown: crate::config::store::Shown, origin: crate::origin::Origin) -> Self {
        Self {
            key: shown.key,
            value: shown.value,
            secret: shown.secret,
            origin,
        }
    }
}

/// The answer to a configuration command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct ConfigReport {
    /// The settings asked about — one for a lookup, all of them for a listing.
    pub settings: Vec<SettingReport>,
    /// Every answer setup writes, in the catalogue's order, whether or not anything holds
    /// it. Never a value: a value is read where it is held, withheld there as it is.
    pub decisions: Vec<DecisionReport>,
    /// Each area the operator declared unmanaged, in the order written, with what it
    /// covers now. Empty where nothing is declared. An area and a reason are the
    /// operator's own text, to be shown as plain text.
    pub unmanaged: Vec<UnmanagedReport>,
    /// How many declared areas `unmanaged` leaves out for being too many.
    pub unmanaged_more: usize,
    /// Whether this command changed, or would change, a setting.
    pub changed: bool,
    /// Whether this was a rehearsal, so a change that `changed` reports was one
    /// that *would* be made rather than one that was.
    pub rehearsed: bool,
    /// What this change costs, where making it decides something with a
    /// consequence — moving the library, turning port forwarding off, or naming a
    /// front door. Stated for a change that is only staged as well as one that
    /// landed, since the moment before it happens is the moment it is worth reading.
    /// Absent for a read, and for a change to a setting nobody catalogued a cost for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consequence: Option<String>,
    /// The difference between the configuration in force and the one proposed, and
    /// where that proposal stands: applied, staged for a confirmation, turned away,
    /// or nothing to do. Absent for a read, which proposes nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<crate::reconfigure::Review>,
    /// Every consumer of the credential a landed change replaced, and how far the change
    /// reached it. Empty where the change replaced no credential that is handed on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consumers: Vec<crate::credential::Propagation>,
}

/// One answer setup writes, as it can be changed afterwards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct DecisionReport {
    /// The setting the answer is kept in.
    pub key: crate::reconfigure::DecisionKey,
    /// What changing it costs.
    pub cost: crate::reconfigure::Cost,
    /// What changing it affects, in the core's words.
    pub affects: String,
    /// Whether the answer is held, in the configuration or the settings store.
    pub held: bool,
    /// Whether its value is withheld as a credential.
    pub credential: bool,
    /// The name `settings set` takes, where the settings store keeps the answer. Absent
    /// where `config set` takes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<String>,
}

/// One area the operator declared unmanaged, as it covers things now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct UnmanagedReport {
    /// The area as written, a control or layout character written as its bytes in hex.
    pub area: String,
    /// Whether `area` was cut short.
    pub area_cut: bool,
    /// The reason the operator gave, written as `area` is.
    pub why: String,
    /// Whether `why` was cut short.
    pub why_cut: bool,
    /// Each thing the area covers now, in the order the stack holds them. Empty where it
    /// covers nothing.
    pub covers: Vec<CoveredReport>,
    /// How many covered things `covers` leaves out for being too many.
    pub covers_more: usize,
}

/// One thing a declaration covers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct CoveredReport {
    /// What it is.
    pub kind: crate::unmanaged::CoveredKind,
    /// Its name: a service's id, a file's place in the stack or the project, or a
    /// setting's key.
    pub name: String,
}

/// What a quality command did to the stored choice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Disposition {
    /// The choice was only shown; nothing was asked to change.
    #[default]
    Shown,
    /// The choice was recorded.
    Recorded,
    /// The choice would be recorded; this was a rehearsal, so it was not.
    Rehearsed,
    /// The choice needs transcoding this host cannot do well, so it was held
    /// rather than recorded without explicit confirmation.
    Held,
    /// The recorded preset was re-asserted over the quality sync config, overwriting
    /// a hand-edit where an ordinary run would have preserved it.
    Reapplied,
    /// A re-assert that was a rehearsal: it reports whether it would overwrite a
    /// hand-edit, and writes nothing.
    WouldReapply,
    /// Each curator's diff was recorded and applied.
    Synced,
    /// A sync that was a rehearsal: each curator's diff is answered, and nothing written.
    WouldSync,
}

/// How a setup run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SetupOutcome {
    /// The reviewed answers were written.
    Applied,
    /// The plan was seen and not applied; nothing was written.
    Abandoned,
    /// Nothing was asked, because this machine was already set up.
    AlreadySetUp,
}

/// What a setup run came to, and what it settled on.
///
/// **Deliberately not the settings themselves.** Setup writes an indexer key and a
/// service password among them, and a report a script can read is a report a script
/// can log — into a file, a CI transcript, somebody's terminal history. So this says
/// what was *decided* and never what was *entered*, and the fields are chosen one at
/// a time rather than by serialising a struct that might later gain a secret.
///
/// The indexer's address is left out for that reason rather than because it is
/// itself a secret: it is entered beside its key, and the two travel together in
/// every place an operator copies them from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct SetupReport {
    /// How the run ended.
    pub outcome: SetupOutcome,
    /// Which ways of downloading the stack was set up for.
    pub protocols: crate::config::Protocols,
    /// Where the library was put, where a location was chosen.
    pub data_root: Option<std::path::PathBuf>,
    /// The user the services run as, as `uid:gid`, where one was set.
    pub service_user: Option<String>,
    /// How each job setup asks this machine to keep running stands, once the answers were
    /// applied: empty where they were not.
    pub background: Vec<BackgroundJob>,
    /// Each flag that was not given and was read as a no.
    pub read_as_no: Vec<String>,
}

/// One job setup asks this machine to keep running, and what came of the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct BackgroundJob {
    /// lemonfiber's own name for it: `boot`, the start that brings the stack back after a
    /// restart, or `watch`, the guard that keeps watch.
    pub name: String,
    /// Whether the operator said yes to it.
    pub wanted: bool,
    /// What stands between it and the machine.
    pub standing: super::Hosting,
    /// Why it could not be installed, or taken off after a no, where it could not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// What does not happen while it is not installed, where it is not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lacking: Option<String>,
    /// The command that installs it.
    pub command: String,
}

/// Where a setup run stands, and what it is still asking for.
///
/// The answer to every step of setup driven from outside this process: a surface
/// asks where the walk is, submits one answer, and is told where the walk is now.
/// Nothing here is a copy of the wizard's own state — it is read off the wizard
/// each time, so a surface cannot hold a stale one and act on it.
///
/// **The answers themselves are never in it.** Setup gathers an indexer key and a
/// provider password, and this report is one a script can log, so it says what was
/// *decided* and never what was *entered* — the same line [`SetupReport`] holds.
/// What will be written is in `plan`, with every credential withheld exactly as
/// `config show` withholds one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct WizardReport {
    /// Whether this machine has setup left to do. False once configuration
    /// exists and nothing is part-way through, which is when a surface directs
    /// the operator to reconfiguration instead of asking the first question again.
    pub offered: bool,
    /// Where this run stands in its lifecycle. `applying` read back here means an
    /// apply stopped part-way, because an apply that is still running is one this
    /// answer is waiting on.
    pub phase: crate::wizard::Phase,
    /// The step the operator is on.
    pub at: crate::wizard::Step,
    /// Whether that step asks a question, as opposed to only informing.
    pub asks: bool,
    /// The house's zone and locale: the ones the operator confirmed or gave, or the ones
    /// proposed from the host's where none are yet.
    pub house: crate::wizard::House,
    /// Every question that applies on this machine and has no answer yet, in the
    /// order they are put.
    pub unanswered: Vec<crate::wizard::Step>,
    /// Whether every applicable question is answered, so the plan can be applied.
    pub ready_for_review: bool,
    /// What applying will write, in the order it will be written, with any value
    /// nobody has argued for showing withheld.
    pub plan: Vec<SettingReport>,
    /// What an apply that stopped part-way had already written, each said plainly.
    ///
    /// The partial state a recovery is chosen about, so whoever chooses has seen it.
    /// Empty for every other phase, and empty too for an apply that stopped before
    /// it wrote anything.
    pub written: Vec<String>,
    /// Whether this stack is set up: a previous run left setup part-way, nothing is
    /// configured and no setup has begun, or it is configured.
    pub setup: SetUp,
    /// What each answer to the question the walk is at means, where a no leaves something out:
    /// absent at every other step.
    pub consequences: Option<Consequences>,
    /// What testing the data location just given found, where one was given.
    ///
    /// Absent for every other answer. A location that does not hardlink is still kept,
    /// because whether to use it anyway is the operator's to decide once they have read
    /// this.
    pub storage: Option<StorageFinding>,
    /// The disk the data location is on, where one was just given and at the review.
    pub disk: Option<DataDisk>,
    /// What Docker says of the engine's version, at the review, where other machines may reach
    /// what the stack publishes on this machine alone.
    pub engine: Option<crate::error::Problem>,
    /// What proving the credential just given came to, where one was given.
    ///
    /// Setup tests an indexer key and a Usenet login against their live services as
    /// they are entered, and this is what the service answered — never what was
    /// entered. One the service refused, or that nothing answered for, is refused
    /// rather than kept, so a kept one was accepted. Absent for every other answer, and
    /// for a step that gave none.
    pub proof: Option<crate::validate::Validation>,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    ///
    /// Said in a field of its own so that a rehearsal is never told from the real run by
    /// its wording alone.
    pub rehearsed: Ran,
    /// What the VPN step asks of the egress guard where one carries the torrents, in the
    /// order it asks it: empty where nothing fills the guard or it asks nothing.
    pub guard: Vec<GuardQuestion>,
    /// How each job setup asks this machine to keep running stands, once the answers were
    /// applied; on a rehearsal, how each stands beside the answer it was given. Empty for
    /// every other step.
    pub background: Vec<BackgroundJob>,
}

/// What the answers to a question of setup mean, said beside it before it is answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Consequences {
    /// What does not happen after a no.
    pub no: String,
    /// What a yes leaves open, where it leaves anything.
    pub yes: Option<String>,
}

/// The disk setup's data location is on, read from its nearest parent that exists where it
/// does not exist yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct DataDisk {
    /// The data location, as it was given.
    pub location: String,
    /// Where that disk is mounted, or nothing where the disk could not be read.
    pub mounted_at: Option<String>,
    /// Whether it is the disk the system runs from.
    pub system: bool,
    /// How many bytes are free on it, or nothing where the disk could not be read.
    pub available: Option<u64>,
}

impl DataDisk {
    /// What setup says of it before its plan is agreed to.
    #[must_use]
    pub fn said(&self) -> String {
        let location = &self.location;
        let (Some(mounted_at), Some(available)) = (&self.mounted_at, self.available) else {
            return format!("The disk {location} is on could not be read.");
        };
        let free = crate::bytes::humanize(available);
        if self.system {
            format!(
                "{location} is on the system disk, the one this computer runs from \
                 ({mounted_at}), with {free} free."
            )
        } else {
            format!("{location} is on the disk mounted at {mounted_at}, with {free} free.")
        }
    }
}

/// What testing a data location for hardlinks found.
///
/// Tested on the location itself where it exists, and otherwise on the deepest parent
/// that does, which is named so that a result read off a parent is never shown as the
/// location's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(tag = "found", rename_all = "kebab-case")]
pub enum StorageFinding {
    /// It hardlinks, so imports are instant and cost no extra disk.
    Links {
        /// The parent the test ran on, where the location did not exist yet.
        inferred_from: Option<std::path::PathBuf>,
    },
    /// It works but cannot hardlink, so every import is a copy.
    CopyOnly {
        /// The filesystem's reason, where it has one that can be named.
        limitation: Option<String>,
    },
    /// It could not be tested, with the platform's words for why.
    Untested {
        /// Why the test could not run.
        reason: String,
    },
}

/// One question the VPN step asks of the service filling `network.egress-guard`.
///
/// Asked in order. A choice offers only the values whose needs the answers before it
/// meet, and a value or a secret is asked only where its own needs are met.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(tag = "asks", rename_all = "kebab-case")]
pub enum GuardQuestion {
    /// One of a setting's values.
    Choice {
        /// The setting.
        setting: String,
        /// What it holds where it is left unanswered.
        default: Option<String>,
        /// Every value it accepts, each with what it is a choice under.
        choices: Vec<crate::model::Choosable>,
        /// What it is for, where its manifest says.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
    },
    /// A setting's value, which only the operator holds.
    Value {
        /// The setting.
        setting: String,
        /// The values of other settings under which it is asked.
        needs: BTreeMap<String, Vec<String>>,
        /// What it is for, where its manifest says.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        description: Option<String>,
    },
    /// A secret, entered without being shown.
    Secret {
        /// The name the secret store holds it under.
        secret: String,
        /// What holding it is for.
        why: String,
        /// The values of settings under which it is asked.
        needs: BTreeMap<String, Vec<String>>,
    },
}

/// Whether a walk through setup was carried out or rehearsed, written as the bare
/// `true` or `false` every other report writes its `rehearsed` as.
///
/// Two words rather than a fourth switch on a report that already holds three, which
/// is a report somebody reads by remembering which `true` means what. On the wire it
/// is the same boolean every report carries, so a client reads one shape.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(into = "bool")]
#[schemars(with = "bool")]
pub enum Ran {
    /// Carried out.
    #[default]
    ForReal,
    /// Rehearsed: none of it was done.
    AsARehearsal,
}

impl From<bool> for Ran {
    fn from(rehearsed: bool) -> Self {
        if rehearsed {
            Self::AsARehearsal
        } else {
            Self::ForReal
        }
    }
}

impl From<Ran> for bool {
    fn from(ran: Ran) -> Self {
        matches!(ran, Ran::AsARehearsal)
    }
}
