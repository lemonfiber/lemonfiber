//! What starting, stopping and resetting the stack answer with.
//!
//! One of the report families the machine-readable contract is made of; they live in
//! separate files and are re-exported as one, so `crate::model::X` reads the same as it
//! always did.

use serde::{Deserialize, Serialize};

/// The VPN's forwarded port across a start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Forwarded {
    /// The port every client last took, where they took one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<u16>,
    /// The port the guard forwards now, where it forwards one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<u16>,
    /// Whether every client inside the guard takes peers on it.
    pub pushed: bool,
}

/// A container the engine holds for the project of a service neither the project nor the
/// operator's overlay declares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct LeftOver {
    /// The service the engine reports it under.
    pub service: String,
    /// The command that removes it.
    pub remove: String,
    /// Whether a start takes away the network it runs on, because a network of the project
    /// needs its addresses.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut_off: bool,
}

/// A run of a service on its schedule that went on after a stop, which does not reach it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct StillGoing {
    /// The service it is a run of.
    pub service: String,
    /// The command that ends it before it ends by itself.
    pub stop: String,
}

/// What a lifecycle command did, or would have done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct LifecycleReport {
    /// The Compose subcommand that was run.
    pub action: String,
    /// What the named forms came to: the profiles, the services they hold, and
    /// what the configuration left out.
    ///
    /// The resolved plan itself rather than a copy of its parts, because it is
    /// stated to the operator before the command runs and read out of the
    /// report afterwards — two accounts of one run, and a second shape for it
    /// would be a way for them to differ.
    pub plan: crate::stack::closure::Plan,
    /// The exact command, so what happened is never a matter of trust. A switch whose stop
    /// failed never ran it, which `switched.failed` says.
    pub command: Vec<String>,
    /// `command` as one line somebody types at this machine's shell. Absent where nothing would run, and where no line
    /// of it is safe to paste, which `command_by_hand` says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command_line: Option<String>,
    /// Each word of `command` no shell is sure to read as it stands, as text for whoever types
    /// the command to type by hand. A client offers no way to copy the command where this
    /// holds any. Empty where `command_line` is there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub command_by_hand: Vec<String>,
    /// Whether this was a rehearsal.
    pub rehearsed: bool,
    /// The exit status, absent for a rehearsal or a signalled process.
    pub status: Option<i32>,
    /// The last lines Compose wrote where the command it ran did not succeed, each value the
    /// secret store holds withheld. Absent where it succeeded, said nothing or did not run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compose_said: Option<String>,
    /// What each service ended up doing, where the action waited to find out, or
    /// where a start did not complete, read once when it ended.
    ///
    /// Empty for actions that do not wait. Stopping is finished when Compose
    /// says it is, and surveying afterwards would only report the absence it
    /// was asked to produce. A start that failed is not waited on, and names every
    /// service it addressed and those they depend on as the engine had them then.
    pub services: Vec<crate::docker::Service>,
    /// What those services amount to, as one word.
    pub condition: Option<crate::docker::Condition>,
    /// Stack files the operator has edited, left as they set them rather than
    /// overwritten with lemonfiber's own. Empty in the ordinary case; a named entry
    /// warns that an upgrade would change a file they changed, and shows the diff.
    pub stack_edits: Vec<StackEdit>,
    /// Host ports this start wants that another Compose project on this machine
    /// already answers on, each named on both sides.
    ///
    /// Empty for every action that starts nothing, and empty on a machine running one
    /// stack. Reported rather than refused: a port somebody deliberately shares is
    /// their business, and the start goes ahead — what this changes is whether an
    /// operator meeting a bind failure knows who is holding the port.
    #[serde(default)]
    pub port_conflicts: Vec<crate::model::ConflictReport>,
    /// What starting the stack did about the VPN's forwarded port, where it did
    /// anything. Absent in the ordinary case — the client was already on it, or
    /// there is no tunnel to forward through — and a sentence where the client was
    /// moved, or could not be.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forwarding: Option<String>,
    /// The VPN's forwarded port before the start and after it, and whether every client
    /// takes it, where the guard forwards one or the clients took one before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forwarded: Option<Forwarded>,
    /// What asking the egress guard to hold its control server to the credential its
    /// adapter was handed came to, where it was more than held at once: the guard
    /// restarted to take it up, or why it did not. Absent where it held it at once or no
    /// guard speaks its contract.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secured: Option<String>,
    /// What holding the outside watcher to the stack's monitors came to, where it was
    /// more than held already: given them, or why not. Absent where it already held them
    /// or nothing fills `status.watch`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watched: Option<String>,
    /// What narrowing moved, where the command was a switch. Absent for every
    /// other action, which is what tells a reader that nothing was left running
    /// on purpose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub switched: Option<Switched>,
    /// Why nothing was run, where a start declined to run anything.
    ///
    /// Absent for every ordinary command, which is what makes it readable: a
    /// lifecycle report with an empty plan and a status of nothing is a report of
    /// something that did not happen, and without this there is nowhere to say
    /// whether that was a fault or the correct answer. A start at a login declines
    /// for three reasons the operator would each act on differently — the stack was
    /// stopped on purpose, autostart was never asked for, or this machine is on its
    /// battery and nobody said to start anyway — and a run nobody is watching has to
    /// leave the reason somewhere a reader finds later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<String>,
    /// The offer a restart answers: the services it would restart, named so that a
    /// restart carrying it back is carried out against those services or refused.
    /// Absent for every other action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<String>,
    /// The operator's overlay and every service it changes, where there is one: merged
    /// over the project this run starts, and held to nothing lemonfiber vets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unvetted: Option<Unvetted>,
    /// Each part this release installs as a plugin that the stack still runs as its own
    /// service, a move in place on offer, and each plugin installed at another copy than
    /// this release's, an update of it on offer: named by every start and taken by none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<crate::app::plugins::MoveOffered>,
    /// Each step that did not follow what this act did, with why and what to do about it. What it
    /// did stands and is not undone for it, whether or not the act itself held, which
    /// `status` says. Absent where every such step came through, where the act owed none, and on a
    /// rehearsal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsettled: Vec<super::Unsettled>,
    /// Each of lemonfiber's own guards this act moved onto its plugin or brought to this
    /// release's copy of it, or on a rehearsal would, for good and with no yes of its own; one it could not move stays on
    /// offer and says why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guards: Vec<crate::update::run::Moved>,
    /// Each part this build carries that the forms hold and this machine has never run,
    /// offered as an install from the build, offline, before anything of the forms is
    /// written or started; answered by [`Self::offer`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub installing: Vec<crate::app::InstallOffered>,
    /// Each running service of another part that a start taking every install in
    /// [`Self::installing`] stops and starts again, by its id: counted in [`Self::offer`].
    /// Empty where nothing is offered, and on a first start, where nothing runs yet.
    pub restarts: Vec<String>,
    /// Every network the engine holds for the project that the project no longer
    /// declares, by the engine's name: disconnected and taken away before a start, or
    /// named and left by a rehearsal. Empty for every other action.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub swept: Vec<String>,
    /// Every network of the project the engine held none of, by the engine's name: created
    /// before a start, or named and left uncreated by a rehearsal. Empty for every other
    /// action.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub networks_created: Vec<String>,
    /// Every network of the project the engine held in another shape than the project
    /// gives it, by the engine's name: taken away and created again before a start, with
    /// every service on it, or named and left by a rehearsal. Empty for every other action.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub networks_recreated: Vec<String>,
    /// Each stopped service whose container is created again before it starts, because a
    /// network of the project it was on is gone or was made anew, or on a rehearsal would be:
    /// what it keeps in its volumes stays. With each, every service inside its network, of
    /// which one may still run. Empty for an action that starts nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub created_again: Vec<CreatedAgain>,
    /// Why the pass service is left out of the project a start writes, where the stream
    /// guard is filled and it is. Absent for every other action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passing: Option<String>,
    /// What it means for the household that this start takes the pass service's container
    /// away, or on a rehearsal would, because the project no longer runs one: in words, with
    /// why. Absent for every other action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unwatched: Option<String>,
    /// Each container of the project whose service neither the project nor the operator's
    /// overlay declares, which lemonfiber leaves alone. Empty for every action but a start.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_over: Vec<LeftOver>,
    /// Each run of a service on its schedule that went on after this stopped what it reaches:
    /// it ends by itself, so it is no failure of the stop, and not everything is stopped
    /// until it does. Empty for an action that stops nothing, and on a rehearsal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub still_going: Vec<StillGoing>,
    /// Why the addresses of the engine's host were not asked or not kept for a fence, where
    /// a service is fenced and they were not; on a rehearsal, that a start asks the engine
    /// first. Absent for every other action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fencing: Option<String>,
    /// Each fenced service a start holds back because no fence can be written for it, in
    /// words naming it and why. Empty for every other action.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unfenced: Vec<String>,
    /// What a start that names fewer forms than the one before it stops lemonfiber looking
    /// after, in words, with the start that keeps it. Absent where it leaves nothing out, and
    /// for every other action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narrowed: Option<String>,
    /// Each running service the project places behind a fence that this act left running
    /// outside it, since it does not reach the service or holds it back. Empty for every
    /// action but a start and a restart, and on a rehearsal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outside_fence: Vec<String>,
    /// Each service declaring egress a start holds back because no egress can be written
    /// for it, in words naming it and why. Empty for every other action.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unegressed: Vec<String>,
    /// Each service a start holds back until the operator gives what it needs to start, and
    /// each held back with one, with everything it waits for and never a value: neither
    /// started nor waited on, and not among the services. Empty for every other action.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<crate::model::Waiting>,
    /// Why the group owning the render devices of the engine's host was not asked or not
    /// kept, where a service takes `render` and it was not. Absent for every other action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rendering: Option<String>,
    /// Each service taking `render` a start writes without the host's render devices, in
    /// words naming it. Empty for every other action.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unrendered: Vec<String>,
    /// What first starting each service it started that the stack held back, or that was
    /// owed a proof, came to: each claim, each part it could not claim and stopped again,
    /// under `unclaimed`, and each owed proof. Absent where it first started none.
    #[serde(flatten)]
    pub first: crate::model::FirstStart,
}

/// One service whose container is created again before a start.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct CreatedAgain {
    /// The service.
    pub service: String,
    /// Whether it still runs: inside the network of one that stopped, so without a network
    /// since then. What it was doing is interrupted.
    pub running: bool,
}

/// The operator's own overlay, named because nothing in it was held to the model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Unvetted {
    /// Where the overlay is.
    pub overlay: String,
    /// Every service it changes, by the names it gives them.
    pub services: Vec<String>,
}

impl Unvetted {
    /// What the overlay changes, said in words: each service by name, or none by name.
    #[must_use]
    pub fn changes(&self) -> String {
        if self.services.is_empty() {
            "changes no service by name".to_owned()
        } else {
            format!("changes {}", self.services.join(", "))
        }
    }
}

/// What narrowing the active set moved.
///
/// Three lists rather than a before and an after, because the operator's question
/// is not "what is running now" — they can ask that — but "what did that do". The
/// middle list is the one that makes the verb worth having: it is the promise that
/// a download in flight was not interrupted to change the shape of the stack
/// around it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct Switched {
    /// Stopped, because the new closure does not hold them. Where the stop failed, only those
    /// that are down.
    pub stopped: Vec<String>,
    /// Started, because the new closure holds them and they were not up. Where the switch
    /// failed, only those that run.
    pub started: Vec<String>,
    /// Left running: the new closure holds them too, so nothing here asked them to
    /// stop. Not a promise that nothing touched them — Compose recreates a container
    /// whose configuration changed — but a promise that narrowing did not.
    pub kept: Vec<String>,
    /// The exact Compose invocation that stopped what fell outside, so a switch is
    /// no more a matter of trust than any other action. Absent where nothing had
    /// to stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_command: Option<Vec<String>>,
    /// `stop_command` as one line somebody types at this machine's shell. Absent where there is none, and where no line
    /// of it is safe to paste, which `stop_command_by_hand` says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_command_line: Option<String>,
    /// Each word of `stop_command` no shell is sure to read as it stands, as text for whoever types
    /// the command to type by hand. A client offers no way to copy the command where this
    /// holds any. Empty where `stop_command_line` is there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stop_command_by_hand: Vec<String>,
    /// Which half of the switch failed. Absent where both held, and on a rehearsal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<SwitchHalf>,
    /// Still running, where the stop failed: the new closure does not hold them, and they did
    /// not go down.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub still_running: Vec<String>,
    /// Not running, where the switch failed: the new closure holds them, and they did not come
    /// up or were never started.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_started: Vec<String>,
    /// Each service the half that failed was about, where the engine would not say afterwards
    /// what runs: named in no other list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unread: Vec<String>,
}

/// One half of a switch, which stops what it leaves behind before it starts anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum SwitchHalf {
    /// The stop of what the new closure does not hold. Nothing was started after it.
    Stop,
    /// The start of what the new closure holds. What it leaves behind was stopped before it.
    Start,
}

/// A stack file the operator edited, preserved rather than overwritten, with the
/// change an upgrade would make shown against it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct StackEdit {
    /// The file's path within the stack directory.
    pub path: String,
    /// The lines that differ between the operator's file and what lemonfiber would
    /// write — theirs marked `-`, lemonfiber's `+`, the matching head and tail left
    /// out. Empty where the two differ only in ways `lines` does not see.
    pub diff: String,
}

/// A part a reset stops because nothing says lemonfiber or somebody else holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct ResetStop {
    /// The part.
    pub part: String,
    /// Every service stopped, the part among them.
    pub services: Vec<String>,
    /// Whether the reset claims the part back first, and stops it only where that does not hold.
    pub unless_claimed: bool,
}

/// What a full reset did, or — until it is confirmed — would do: the operator edits it
/// reverts back to lemonfiber's own state, and whether it was carried out or only shown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub struct ResetReport {
    /// The operator's edits that were reverted — or, unconfirmed, that a reset would
    /// revert — each with the diff of what is lost against what lemonfiber restores.
    pub reverted: Vec<StackEdit>,
    /// The service connections whose drifted value was reverted to lemonfiber's — or,
    /// unconfirmed, would be — each named as it reads in a seed report.
    pub reverted_connections: Vec<String>,
    /// Each connection the reset could not put back, and how it stands: one whose service
    /// refused it or did not answer, a part it could not
    /// claim back, which a confirmed reset stops again with each service started with it, a
    /// part whose adapter does not offer to say who holds it, and a service a claim started
    /// again beside which a sibling the one gate holds was left as it is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_put_back: Vec<crate::seed::Wiring>,
    /// Each part a reset stops because it cannot tell who holds it, with every service stopped
    /// with it: what the yes covers, on a reading and once it is carried out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<ResetStop>,
    /// Each file the reset writes beside the edits it reverts, by its path: a file of the stack,
    /// the project, the profiles and the labels beside it, where it is missing or behind what
    /// lemonfiber would write, and a service's secrets file that does not hold what lemonfiber
    /// would write there. What lemonfiber records of its own acts is in `records`, as one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub writes: Vec<String>,
    /// The directory of lemonfiber's own records of what it wrote and changed, which the reset
    /// writes too. Absent where it changes nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub records: Option<String>,
    /// Whether answering this reading's offer would change anything: an edit or a connection
    /// reverted, a part stopped, a file written or a guard moved. Never on a reset carried out.
    pub pending: bool,
    /// Each service a stop of a part the reset could not claim back left running, with why;
    /// none where every such part was stopped.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unstopped: Vec<super::Unstopped>,
    /// Whether the reset was carried out, or only previewed pending confirmation.
    pub confirmed: bool,
    /// The name of this reading, which the reset takes as its yes.
    pub offer: String,
    /// Each step after the act that did not come through, with why and what to do about it. The
    /// act held and is not undone for it. Absent where every such step came through, where the
    /// act owed none, and on a rehearsal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsettled: Vec<super::Unsettled>,
    /// What is said of each monitor the outside watcher lost to the act, its history with it,
    /// or would lose on a reading, or why it kept one back. Absent where it lost none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watched: Option<String>,
    /// Each of lemonfiber's own guards this act moved onto its plugin after its own
    /// change, or on a reading would move, for good and with no yes of its own; one it
    /// could not move stays on offer and says why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guards: Vec<crate::update::run::Moved>,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    ///
    /// Said in a field of its own so that a rehearsal is never told from the real run by
    /// its wording alone.
    pub rehearsed: bool,
}

impl ResetReport {
    /// Whether answering this reading's offer would change anything.
    #[must_use]
    pub(crate) fn would_change(&self) -> bool {
        !self.reverted.is_empty()
            || !self.reverted_connections.is_empty()
            || !self.stops.is_empty()
            || !self.writes.is_empty()
            || self.guards.iter().any(|guard| guard.why.is_none())
    }
}
