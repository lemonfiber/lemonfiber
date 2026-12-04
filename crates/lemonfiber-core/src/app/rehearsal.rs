//! What a rehearsal means, command by command.
//!
//! `--dry-run` is one flag over a surface of fifty-odd commands, and until this
//! existed it was a boolean each handler was trusted to read. Sixteen of them never
//! read it at all, and a handler that does not read it does not fail — it performs
//! the write and reports it as a rehearsal, which is the one outcome worse than not
//! offering the flag at all. An absent flag errors and the operator finds out; an
//! accepted one that does nothing takes a decision they explicitly declined to take.
//!
//! Reading it late is the same defect wearing a better disguise. Every lifecycle
//! command wrote the whole embedded stack to disk before it could build the
//! invocation it would report, and the gate against running Compose sat below that —
//! so the seven commands held up as the ones that got this right had each already
//! written the stack out by the time they decided not to run anything.
//!
//! So the decision is taken here instead, once per command, in a match the compiler
//! checks. A new command does not compile until somebody has said which of the four
//! answers below it gives, and [`super::dispatch`] acts on the answer before the
//! handler is reached. Forgetting is not a thing that can happen quietly: it is a
//! build failure while a command is being added, and a refusal afterwards.
//!
//! The four answers are deliberately not three. "Cannot be rehearsed" and "has not
//! been taught to rehearse yet" both refuse the flag, and an operator reading one
//! message wants to know which they are looking at — the first will not change, and
//! the second is a row on a board somebody is working through. Collapsing them would
//! turn the temporary into the permanent by making them indistinguishable.
//!
//! What a rehearsal must *say* is not decided here. It is said in the same words the
//! real run uses, by the same code path, because there is no second path: a handler
//! reports the report it would have filled in and stops short of the one irreversible
//! step. See `.docs/architecture/rehearsal.md`.

use crate::companion::Asked as Pairing;
use crate::error::Problem;
use crate::model::kind::{self, Kind};

use super::command::{
    Asking, Diagnosing, Gathering, Keeping, Linking, MigrateAction, Queueing, Settling, Teardown,
    Tracing,
};
use super::disturbance::Situation;
use super::engine::Waiting;
use super::setup::SetupAction;
use super::{authoring, plugins};
use super::{Command, Ctx, Viewing, Wishing};

/// Why a search cannot be rehearsed.
///
/// Beside the other two rather than inside the arm that gives it: three sentences of
/// the same kind, said to an operator who has met one of them before, are worth
/// reading together — and an arm that is a pattern and a name reads as a decision
/// rather than as a paragraph.
const A_SEARCH_IS_THE_ANSWER: &str = "a search is the indexer's answer, which does not \
     exist until the indexer has been asked — and asking spends one of the queries the \
     operator's subscription allows that day";

/// Why the disruptive checks cannot be rehearsed.
const THE_CHECK_IS_THE_DISRUPTION: &str = "the disruptive checks find out what happens \
     by making it happen — a killswitch that has not been tested is a killswitch nobody \
     knows about, and there is nothing to predict from";

/// Why pairing material cannot be rehearsed.
const MATERIAL_IS_MATERIAL: &str = "pairing material is the answer itself — a rehearsed \
     one would be real material a phone could pair with, made by a run that promised to \
     make nothing";

/// Why a walkthrough cannot be rehearsed.
const THE_WALK_IS_THE_OBSERVATION: &str = "a walkthrough is an end-to-end observation — \
     what it reports is what this stack actually did with a real item, which cannot be \
     known without asking it to";

/// Why recording a plugin's run proofs cannot be rehearsed.
const A_RECORDING_IS_THE_RUN: &str = "a recording is what the plugin's services answered \
     when they were run, which does not exist until they have been — --check holds a \
     run to what is recorded and writes nothing";

/// Why setting the password cannot be rehearsed.
pub(super) const A_PASSWORD_IS_TYPED: &str =
    "a password is what the operator types, and a rehearsal \
     would take one and throw it away";

/// What a rehearsal means for one command.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rehearsal {
    /// Nothing to rehearse: the command changes nothing, so the rehearsal *is* the
    /// command and runs exactly as it always does.
    Reads,
    /// Reported rather than carried out. The handler builds the report it would have
    /// filled in and stops short of the step that cannot be taken back.
    Reports,
    /// The effect cannot be known without producing it, so there is nothing honest to
    /// report. The flag is refused, with this as the reason.
    Cannot(&'static str),
    /// State-changing, and not taught to report yet. The flag is refused rather than
    /// ignored, which is the whole of the difference this module exists to make.
    Untaught,
}

/// What was asked for, and what a rehearsal of it comes to.
///
/// One value rather than two lookups because they are one decision: the name is what
/// a refusal has to say, and a name kept in a second table is a name that stops
/// matching the verdict beside it.
pub struct Asked {
    /// The command as an operator names it.
    pub named: &'static str,
    /// What a rehearsal of it means.
    pub rehearsal: Rehearsal,
    /// Which situation it puts the stack in, where it is one of the verbs that start
    /// or stop services. `None` means unstated rather than free: setup, an uninstall
    /// and a restore take something away too, and what bounds each of them is a
    /// different subsystem's answer.
    pub disturbs: Option<Situation>,
    /// The kinds a report of it is written under, where it reports one.
    ///
    /// Every one of them says whether it was a rehearsal, because a surface that
    /// asked for one is owed an answer that says so in a field of its own — and this
    /// is the list that is held to that, kind by kind. Empty for a command that reads
    /// or refuses, which has no rehearsal to report.
    pub answers: &'static [Kind],
}

impl Asked {
    /// The same answer, putting the stack in `situation` while it runs.
    #[must_use]
    pub const fn disturbing(self, situation: Situation) -> Self {
        Self {
            disturbs: Some(situation),
            ..self
        }
    }
}

/// What a verb that starts or stops services reports under.
const LIFECYCLE: &[Kind] = &[kind::LIFECYCLE];

/// What putting a plugin on, taking one off or moving one along reports under.
const PLUGINS: &[Kind] = &[kind::PLUGINS];

/// What replacing a credential or ending a grant reports under.
const CREDENTIALS: &[Kind] = &[kind::CREDENTIALS];

/// What changing what the household may ask for, or deciding what it asked, reports under.
const HOUSEHOLD: &[Kind] = &[kind::HOUSEHOLD];

/// What each way of moving in beside a setup already here reports under.
const MOVING_IN: &[Kind] = &[
    kind::ADOPTION,
    kind::IMPORT,
    kind::BESIDE,
    kind::REPLACEMENT,
];

/// What replacing the certificate a paired phone pins reports under.
const CERTIFICATE: &[Kind] = &[kind::CERTIFICATE];

/// A command that changes nothing, so the rehearsal is the command.
const fn reads(named: &'static str) -> Asked {
    Asked {
        named,
        rehearsal: Rehearsal::Reads,
        disturbs: None,
        answers: &[],
    }
}

/// What stopping the stack as `teardown` asks disturbs.
const fn stopping(teardown: &Teardown) -> Situation {
    match teardown.wait {
        Waiting::ForTheDownloads => Situation::StoppingAfterDownloads,
        Waiting::Never => Situation::Stopping,
    }
}

/// A command that reports what it would do and stops short of doing it, under these kinds.
const fn reports(named: &'static str, answers: &'static [Kind]) -> Asked {
    Asked {
        named,
        rehearsal: Rehearsal::Reports,
        disturbs: None,
        answers,
    }
}

/// A command whose effect cannot be known without producing it.
const fn cannot(named: &'static str, why: &'static str) -> Asked {
    Asked {
        named,
        rehearsal: Rehearsal::Cannot(why),
        disturbs: None,
        answers: &[],
    }
}

/// What a member's viewing requests are: each reports, and a rehearsal of a grant or of
/// progress writes nothing to the media server.
const fn wished(wishing: &Wishing) -> Asked {
    match wishing {
        Wishing::Find { .. } => reads("household search"),
        Wishing::Kinds { .. } => reads("household kinds"),
        Wishing::Ask { .. } | Wishing::Collect { .. } => reports("household ask", &[kind::ASKED]),
    }
}

const fn traced(tracing: &Tracing) -> Asked {
    if tracing.searching {
        cannot("trace --search", A_SEARCH_IS_THE_ANSWER)
    } else {
        reads("trace")
    }
}

const fn queued(queueing: Queueing) -> Asked {
    match queueing {
        Queueing::Read => reads("queue"),
        Queueing::Heal => reports("queue heal", &[kind::QUEUE]),
    }
}

/// What a settings command is: a read, or a change to the settings store.
const fn settled(settling: &Settling) -> Asked {
    match settling {
        Settling::Read => reads("settings"),
        Settling::Set { .. } => reports("settings set", &[kind::SETTINGS]),
        Settling::Clear { .. } => reports("settings clear", &[kind::SETTINGS]),
    }
}

/// What a doctor run is.
///
/// The killswitch check *is* the disruption. It takes the tunnel's own route down
/// inside the container and watches what the rest of the stack does, which is the only
/// way to find out whether anything leaks. A rehearsal of it could report the intent and
/// nothing about the outcome, and the outcome is the whole of what was asked for.
const fn diagnosed(diagnosing: &Diagnosing) -> Asked {
    match diagnosing {
        Diagnosing {
            disruptive: true, ..
        } => cannot("doctor --disruptive", THE_CHECK_IS_THE_DISRUPTION),
        Diagnosing { accept: None, .. } => reads("doctor"),
        Diagnosing { .. } => reports("doctor --accept", &[kind::DOCTOR]),
    }
}

const fn viewed(viewing: &Viewing) -> Asked {
    match viewing {
        Viewing::Title { .. } => reports("title", &[kind::TITLE]),
        Viewing::PartWay { .. } => reports("part-way", &[kind::PART_WAY]),
        Viewing::Grant { .. } => reports("grant", &[kind::GRANT]),
        Viewing::Watched { .. } => reports("watched", &[kind::WATCHED]),
        Viewing::Channels { .. } => reports("channels", &[kind::CHANNELS]),
        Viewing::Guide { .. } => reports("guide", &[kind::GUIDE]),
        Viewing::Tune { .. } => reports("tune", &[kind::TUNED]),
        Viewing::Play { .. } => reports("play", &[kind::PLAY]),
        Viewing::FlagSubtitle { .. } => reports("subtitle-flag", &[kind::SUBTITLE_FLAG]),
    }
}

/// What pairing a companion comes to: pairing is refused, and a certificate replacement
/// unconfirmed already is the rehearsal, what replacing costs with nothing replaced.
const fn paired(pairing: Pairing) -> Asked {
    match pairing {
        Pairing::Pair => cannot("companion pair", MATERIAL_IS_MATERIAL),
        Pairing::Certificate { .. } => reports("companion certificate", CERTIFICATE),
    }
}

impl Command {
    /// What this command is, as the one table describing every command says.
    #[must_use]
    pub const fn asked(&self) -> Asked {
        described(self)
    }
}

/// What each command is: the name an operator knows it by, what a rehearsal of it
/// comes to, and what it takes away while it runs.
///
/// One table for all three, so a command added to [`Command`] is described once.
/// Exhaustive on purpose, and the reason this is a function rather than a field on
/// each handler: a handler carrying its own answer can be added without one, and
/// nothing would say so. Here, the build says so.
///
/// The sub-actions that are split are split because the split is real — reading a
/// credential and rotating one arrive as the same command, and refusing the flag on
/// the read would be refusing it on something that changes nothing.
const fn described(command: &Command) -> Asked {
    match command {
        // Reads. Nothing here reaches for anything it could put back.
        Command::Version => reads("version"),
        Command::Forms | Command::Preview { .. } => reads("forms"),
        Command::ConfigGet { .. } => reads("config get"),
        Command::ConfigShow => reads("config"),
        Command::History => reads("history"),
        Command::Status { .. } => reads("ps"),
        Command::Stuck => reads("stuck"),
        Command::Automations => reads("automations"),
        Command::Boot => reads("boot"),
        Command::Watcher => reads("watcher"),
        Command::Copying => reads("copying"),
        Command::Queue(queueing) => queued(*queueing),
        Command::FrontDoor(_) => reads("front-door"),
        Command::Stack => reads("stack"),
        Command::Settled => reads("settled"),
        Command::News => reads("news"),
        Command::Playing { .. } => reads("playing"),
        Command::Companion(pairing) => paired(*pairing),
        Command::Explain { .. } => reads("explain"),
        Command::Glossary => reads("glossary"),
        Command::Clients => reads("clients"),
        Command::Catalogue => reads("catalogue"),
        Command::Wiring(Linking::Read) => reads("wiring"),
        Command::Settings(settling) => settled(settling),
        Command::Outbound => reads("outbound"),
        Command::Provenance => reads("provenance"),
        Command::Stored => reads("stored"),
        Command::Archives => reads("archives"),
        Command::Migrate(MigrateAction::Survey) => reads("migrate"),
        Command::Credentials(Asking::Read | Asking::Reveal { .. }) => reads("credentials"),
        Command::Hosting(Keeping::Read) => reads("hosting"),
        Command::Setup(SetupAction::Where) => reads("setup --status"),
        Command::Support(Gathering { write: false, .. }) => reads("support"),
        // It replaces nothing, and what it answers with is the command for whichever
        // tool owns the copy that is running. The one thing a rehearsal holds back is
        // the note it keeps of having asked, so that a question does not move the day
        // the next real run is due to ask on.
        Command::SelfUpdate { .. } => reads("update self"),

        // A search asks an indexer, and the answer exists only once it has been
        // asked. Refused rather than reported because the asking is the part with a
        // cost: an indexer allows a fixed number of queries a day, and one spent on
        // a rehearsal is one the operator no longer has.
        Command::Trace(tracing) => traced(tracing),

        Command::Doctor(diagnosing) => diagnosed(diagnosing),

        // The same shape as the disruptive doctor run: a walk adds an item, waits for the
        // stack to do something with it, and reports what actually happened at each
        // stage. What it would report is what the stack did, and a rehearsal has no stack
        // doing anything.
        Command::Walkthrough { .. } => cannot("walkthrough", THE_WALK_IS_THE_OBSERVATION),
        Command::WalkthroughOffer => reads("walkthrough offer"),
        Command::Surface(asked) => surfacing::surfaced(asked),
        Command::Admission(asked) => keyed::admitting(asked),
        Command::Logs(_) => reads("logs"),
        Command::InFlight { .. } => reads("in flight"),
        Command::Served(_) => reads("ui"),
        Command::Serving => reads("served"),

        // Reports. Each of these builds the report it would have filled in and stops
        // before the step it cannot take back.
        Command::Up { .. } => reports("up", LIFECYCLE).disturbing(Situation::Starting),
        // A boot runs the same start in the middle by calling it, and is held to the same
        // clock: what it was prepared to wait is what somebody reads back afterwards to
        // understand why a four-in-the-morning start gave up when it did.
        Command::AtBoot => reports("up --at-boot", LIFECYCLE).disturbing(Situation::Starting),
        Command::Run { .. } => reports("run", &[kind::RAN]),
        Command::Start { .. } => reports("start", LIFECYCLE).disturbing(Situation::Starting),
        Command::Down(teardown) => reports("down", LIFECYCLE).disturbing(stopping(teardown)),
        Command::Halt(_) => reports("stop", LIFECYCLE).disturbing(Situation::Stopping),
        Command::Switch { .. } => reports("switch", LIFECYCLE).disturbing(Situation::Switching),
        Command::Restart(_) => reports("restart", LIFECYCLE).disturbing(Situation::Restarting),
        Command::Pull { .. } => reports("pull", LIFECYCLE).disturbing(Situation::Fetching),
        Command::ConfigSet(_) => reports("config set", &[kind::CONFIG]),
        Command::Plugins(_) | Command::PluginCatalogue => plugin(command),
        Command::Authoring(asked) => authored(asked),
        Command::Password => cannot("ui --set-password", A_PASSWORD_IS_TYPED),
        Command::Wiring(Linking::Fill(_)) => reports("wiring fill", &[kind::SUBSTITUTION]),
        Command::Quality(_) | Command::QualityMusic { .. } | Command::Subtitles(_) => held(command),
        Command::Alerts(_) => reports("alerts", &[kind::ALERTS]),
        Command::Household { .. } => reports("household", HOUSEHOLD),
        Command::Held(_) => reports("held", &[kind::HELD]),
        Command::Viewing(viewing) => viewed(viewing),
        Command::Wish(wishing) => wished(wishing),
        Command::Allowing(_) => reports("allow", HOUSEHOLD),
        Command::Deciding(_) => reports("decide", HOUSEHOLD),
        Command::Expiring(_) => reports("expiring", HOUSEHOLD),
        Command::Hosting(_) => reports("hosting", &[kind::HOSTING]),
        Command::Invite(_) => reports("invite", &[kind::INVITATION]),
        Command::Reissue { .. } => reports("reissue", &[kind::INVITATION]),
        Command::Handoff { .. } => reports("household handoff", &[kind::HANDOFF]),
        Command::Forget { .. } => reports("forget", &[kind::STORED]),
        Command::Space(_) => reports("space", &[kind::SPACE]),
        Command::StopSeeding(_) => reports("stop-seeding", &[kind::STOP_SEEDING]),
        Command::Bandwidth(_) => reports("bandwidth", &[kind::BANDWIDTH]),
        Command::Downloads(_) => reports("downloads", &[kind::PAUSING]),
        Command::Keys(asked) => keyed::keyed(asked),
        Command::DeviceKeys(asked) => keyed::devices(asked),
        Command::PushEndpoints(asked) => keyed::pushing(asked),
        Command::Notify(asked) => keyed::notifying(asked),
        Command::Uninstall(_) => reports("uninstall", &[kind::UNINSTALL]),
        // A guard is the one command with no ending of its own, so a rehearsal of it
        // cannot be the command run with the last step left out — it would hold the
        // terminal until the drive was pulled. What it reports instead is the watch it
        // would keep: the location, how often it would look, and the invocation it
        // would run the moment that location went. The invocation is the lifecycle
        // stop's own, built by the same path a real watch builds it with.
        Command::Watch { .. } => reports("watch", &[kind::WATCH]),
        // Which changes would go back, and which of them need a service that is
        // answering. The judgement is already made before anything is touched, because
        // a run goes back whole or not at all — so the report a rehearsal wants is the
        // one this command has already formed by the time it would act.
        Command::Undo { .. } => reports("undo", &[kind::UNDO]),
        // Which credential would be replaced, where its value lives, and what would
        // still need doing before every consumer held the new one. No replacement is
        // generated: a value minted to describe a rotation is a secret that exists
        // because somebody asked a question, and it would have to go somewhere.
        Command::Credentials(Asking::Revoke { .. }) => reports("credentials revoke", CREDENTIALS),
        Command::Credentials(_) => reports("credentials --rotate", CREDENTIALS),
        // What a capture would hold, how large it would be, and the exact path it
        // would be written to — read off the same room check a real capture makes
        // before it writes anything.
        Command::Backup { .. } => reports("backup", &[kind::BACKUP]),

        // The eight whose yes a rehearsal takes back. Each already answers twice —
        // unconfirmed it says what it would do, confirmed it does it — so the report a
        // rehearsal wants is the one it already gives, in the same words. See
        // [`unconfirmed`].
        Command::Migrate(_) => reports("migrate", MOVING_IN),
        Command::Remove { .. } => reports("remove", &[kind::REMOVAL]),
        Command::QualityUpgrade { .. } => reports("quality upgrade", &[kind::UPGRADE]),
        Command::Repair { .. } => reports("doctor --fix", &[kind::REPAIR]),
        Command::Reset { .. } => reports("reset", &[kind::RESET]),
        Command::Update(_) => reports("update", &[kind::UPDATE]),
        Command::Restore(_) => reports("restore", &[kind::RESTORE]),
        Command::Support(_) => reports("support --write", &[kind::BUNDLE]),

        // Setup is split where the split is real, the way `credentials` and `doctor`
        // are. Reading where the walk stands changes nothing; every other step records
        // something — an answer into the resumable progress file, or the whole of the
        // configuration — and each reports what it would record instead of recording
        // it. The answers gathered so far are the report either way, so a rehearsal is
        // the same walk with the file left alone.
        Command::Setup(_) => reports("setup", &[kind::WIZARD]),

        // One pass over one graph, reported per connection: the field, what the service
        // holds now, and what would be pushed. The three-way reconcile every driver
        // already reads a connection through is what produces that, so the gate sits at
        // each write inside those same drivers rather than above the pass — a rehearsal
        // stopped at the door would have nothing to say, and one that surveyed
        // separately would be a second opinion about what lemonfiber intends.
        //
        // Adopting is the same survey in the other direction: nothing is written to any
        // service, and what a real run would move is lemonfiber's record of what it
        // expects, so a rehearsal of it names the values that would be taken on.
        Command::Seed => reports("seed", &[kind::SEED]),
        Command::Adopt => reports("adopt", &[kind::SEED]),
    }
}

/// Whether this run may go ahead, or the refusal to give instead of running it.
///
/// Consulted by [`super::dispatch`] before the handler is reached, which is the whole
/// of what makes the verdict above binding: a handler asked to decide for itself can
/// be written without deciding, and what that looks like from outside is the write
/// happening and the report calling it a rehearsal.
///
/// # Errors
///
/// Returns the [`Problem`] that refuses `--dry-run` where this command cannot be
/// rehearsed, or has not been taught to report what it would do.
pub fn permitted(command: &Command, ctx: &Ctx) -> Result<(), Box<Problem>> {
    if !ctx.dry_run {
        return Ok(());
    }
    verdict(&command.asked())
}

mod choosing;
mod kept;
mod keyed;
mod refusing;
mod surfacing;
mod withheld;

use choosing::held;
pub use kept::keeps_its_own_record;
pub use refusing::{not_taught_yet, verdict, REFUSALS};
pub use withheld::carried;
/// Whether a command is carried out without what `dispatch` settles about a stack first.
///
/// A read of a plugin's own source needs no stack. A read a surface polls, and what a
/// surface does on every request or on a timer, would settle the stack and say its
/// warnings again each time.
#[must_use]
pub const fn unsettled(command: &Command) -> bool {
    matches!(
        command,
        Command::Authoring(_) | Command::Admission(_) | Command::Surface(_)
    )
}

/// What reading a plugin's own source reads and writes: recording writes what it takes,
/// unless it is holding what it takes to what is there.
const fn authored(asked: &authoring::Asked) -> Asked {
    match asked {
        authoring::Asked::Claims { .. } => reads("plugin claims"),
        authoring::Asked::Published(authoring::Document::Schema) => reads("plugin schema"),
        authoring::Asked::Published(authoring::Document::Points) => {
            reads("plugin extension-points")
        }
        authoring::Asked::Published(authoring::Document::Vocabulary) => {
            reads("plugin capabilities")
        }
        authoring::Asked::Conform { .. } => reads("plugin conform"),
        authoring::Asked::Provenance { .. } => reads("plugin provenance"),
        authoring::Asked::Record { taking, .. } if taking.check => reads("plugin record --check"),
        authoring::Asked::Record { .. } => cannot("plugin record", A_RECORDING_IS_THE_RUN),
    }
}

/// What a run of a plugin command reads, writes and disturbs.
const fn plugin(command: &Command) -> Asked {
    let Command::Plugins(asked) = command else {
        return reads("plugin catalogue");
    };
    match asked {
        plugins::Asked::Installed | plugins::Asked::Recorded => reads("plugin installed"),
        // Everything it changes is settled before anything is touched: the manifest
        // is read, what the install decides is settled, and where every one of its
        // writes lands is derived without a disk under it. A rehearsal does all of
        // that, states it, and stops short of carrying it out — so what it reports is
        // what the real run reports rather than a summary of it.
        plugins::Asked::Install { .. } => reports("plugin install", PLUGINS),
        // The same, read backwards. What a removal puts back is judged before a byte of
        // it is touched — the rollback layer's own judgement, which is the whole of
        // what can be known without acting — and what it would leave with nothing
        // filling it is a fact about the record rather than about a machine mid-run.
        // Taking a plugin off stops its containers through the same engine stop, held to
        // the same grace.
        plugins::Asked::Remove { .. } => {
            reports("plugin remove", PLUGINS).disturbing(Situation::Stopping)
        }
        // Both of those at once, as the one account the update is. What goes back is the
        // rollback layer's judgement and what comes on is the install's settled writes
        // and declared proofs, and neither needs anything touched to be known.
        // The version installed comes off and another comes on in its place, held to the
        // same settle wait a switch is.
        plugins::Asked::Update { .. } => {
            reports("plugin update", PLUGINS).disturbing(Situation::Switching)
        }
        plugins::Asked::Prove { .. } => reports("plugin prove", PLUGINS),
        // The recipe's calls are made only on the real run; a rehearsal reads the recipe,
        // checks the offer and every approval, and says what the run would make.
        plugins::Asked::Run { .. } => reports("plugin run", PLUGINS),
    }
}

#[cfg(test)]
mod tests;
