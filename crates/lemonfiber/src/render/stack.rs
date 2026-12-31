//! What the stack is doing, and what a command did to it.
//!
//! One of the renderers, its own file so each answer's shape is read on its own.
//! Every one of them builds lines and hands them back; the printer is at the edge.

use lemonfiber_core::docker::{Condition, Service, State, Undeclared};
use lemonfiber_core::model::{ConflictReport, LifecycleReport, StatusReport, SwitchHalf, Switched};
use lemonfiber_core::stack::closure::{Filtered, Footprint, Plan, Protocol, Running};
use lemonfiber_error::plural::s;
use lemonfiber_words::text::plain;

use super::Lines;

mod reset;
mod scheduled;
mod watched;
pub(super) use reset::reset;
pub(super) use watched::watch;

/// What naming a set of forms comes to, in the words to say before acting on it.
///
/// The services rather than the profiles, because a profile is an implementation
/// detail the operator was never shown and a service is the name they will see in
/// every other report — and the count, so a form that quietly grew is visible as a
/// number before it is a screenful.
pub(super) fn preview(plan: &Plan) -> Lines {
    let mut lines = affects(plan, Doing::Starting);
    lines.extend(running(&plan.running));
    lines.extend(estimate(&plan.footprint));
    lines
}

/// Which of the services a start would reach are already running, and so stay as
/// they are.
///
/// Said only where there are some, and said as unread where the engine would not
/// answer, so a plan never reads as bringing up what is already up.
fn running(running: &Running) -> Lines {
    let mut lines = Lines::default();
    match running {
        Running::Unread => {
            lines.put("whether any of these are already running could not be read".to_owned());
        }
        Running::Read(up) if !up.is_empty() => {
            lines.put(format!(
                "already running, and left as they are: {}",
                up.join(", ")
            ));
        }
        Running::Unasked | Running::Read(_) => {}
    }
    lines
}

/// The memory the stack estimates a plan needs, said as the stack's estimate.
///
/// Worded as an estimate every time, because a figure read as a measurement is one an
/// operator believes, and nothing here has measured anything. The services that state
/// no estimate are named, so a sum that leaves them out says so.
fn estimate(footprint: &Footprint) -> Lines {
    let mut lines = Lines::default();
    let silent = footprint.unestimated.join(", ");
    match (footprint.estimated_mib, silent.is_empty()) {
        (0, true) => {}
        (0, false) => lines.put(format!("the stack states no memory estimate for {silent}")),
        (mib, true) => lines.put(format!("the stack estimates about {mib} MiB of memory")),
        (mib, false) => lines.put(format!(
            "the stack estimates about {mib} MiB of memory, leaving out {silent}, \
             which state no estimate"
        )),
    }
    lines
}

/// Which way round an operation is about to move things.
///
/// Only the verb differs: the services a form holds are the same ones whether they
/// are about to go up or come down, so an operator reads one sentence in both cases
/// and the closure is resolved once by the same code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Doing {
    /// About to bring them up.
    Starting,
    /// About to take them down.
    Stopping,
}

impl Doing {
    /// The verb, agreeing with however many forms were named.
    const fn verb(self, several: bool) -> &'static str {
        match (self, several) {
            (Self::Starting, false) => "starts",
            (Self::Starting, true) => "start",
            (Self::Stopping, false) => "stops",
            (Self::Stopping, true) => "stop",
        }
    }
}

/// What naming these forms will affect, said before anything is done to them.
///
/// The operator is told which services an operation reaches *before* it reaches them,
/// so a command that touches more than they meant is something they see coming rather
/// than something they read about afterwards.
pub(crate) fn affects(plan: &Plan, doing: Doing) -> Lines {
    let mut lines = Lines::default();
    let count = plan.services.len();
    // Two forms are a plural subject and take a plural verb. Naming several at
    // once is ordinary — `up full proxy` is the documented way to compose them —
    // so this is a sentence an operator reads, not a corner.
    let verb = doing.verb(plan.forms.len() != 1);
    lines.put(format!(
        "{} {verb} {count} service{}: {}",
        plan.forms.join(" and "),
        s(count),
        plan.services.join(", ")
    ));
    lines.extend(left_out(plan));
    lines
}

/// What the configuration left out of a closure, and what each one wanted.
///
/// Said whenever a plan is, and that is the point: an operator seeing eleven
/// services where they expected fourteen is owed the reason at the moment they
/// notice, not in a diagnostic they have to think to run.
fn left_out(plan: &Plan) -> Lines {
    let mut lines = Lines::default();
    for out in &plan.dropped {
        lines.put(format!(
            "left out: {} — {}",
            out.profile,
            wanting(out.needs)
        ));
    }
    lines.extend(vanished(plan));
    lines
}

/// Each installed plugin naming forms the stack no longer declares, with those forms.
fn vanished(plan: &Plan) -> Lines {
    let mut lines = Lines::default();
    for one in &plan.vanished {
        lines.put(format!(
            "{} names forms this stack no longer declares: {}",
            one.plugin,
            one.forms.join(", ")
        ));
    }
    lines
}

/// The provider a dropped profile could not run without, as a sentence.
fn wanting(needs: Protocol) -> &'static str {
    match needs {
        Protocol::Usenet => "no Usenet provider is configured",
        Protocol::Torrent => "no VPN and torrent client are configured",
    }
}

/// What narrowing the active set moved, a line per direction.
///
/// A direction that moved nothing is left unsaid rather than reported as none: on a
/// stack that was down, "stopped: nothing" and "kept: nothing" are two lines that
/// tell the operator only that they read the report.
fn moved(switched: &Switched) -> Lines {
    let mut lines = Lines::default();

    // Nothing moved is an answer rather than an absence. An operator who asked for a
    // shape the stack is already in should be told so, not left to infer it from a
    // report that says only which profiles were named. What is still running is listed
    // underneath, because "already in that shape" is worth more with the shape beside
    // it.
    if switched.failed.is_none() && switched.stopped.is_empty() && switched.started.is_empty() {
        lines.put("already in that shape — nothing was stopped or started");
    }

    for (what, services) in [
        ("stopped", &switched.stopped),
        ("started", &switched.started),
        (
            "still running, since they did not stop",
            &switched.still_running,
        ),
        ("not started", &switched.not_started),
        ("not known whether they run", &switched.unread),
        ("kept running", &switched.kept),
    ] {
        if !services.is_empty() {
            lines.put(format!("{what}: {}", services.join(", ")));
        }
    }
    lines
}

/// What to say about a lifecycle run Compose did not carry out.
///
/// The code is named because it is the operator's way into Compose's own account of
/// what went wrong, and because it is the number a script's caller will branch on. A
/// run carrying no code at all was signalled rather than ended — a different thing to
/// have happened, and a different thing to go looking into.
///
/// Of a switch, the half that failed is named, since what is down now follows from it.
fn unfinished(report: &LifecycleReport) -> String {
    let half = match report.switched.as_ref().and_then(|one| one.failed) {
        Some(SwitchHalf::Stop) => "nothing was started, since stopping failed: ",
        Some(SwitchHalf::Start) => "starting failed: ",
        None => "",
    };
    match report.status {
        Some(code) => format!(
            "{} did not finish — {half}Compose exited {code}",
            report.action
        ),
        None => format!(
            "{} did not finish — {half}Compose was stopped before it ended",
            report.action
        ),
    }
}

/// What a start would take from the outside watcher, said before anybody agrees to it.
pub(crate) fn unwatching(report: &LifecycleReport) -> Lines {
    let mut lines = Lines::default();
    if let Some(said) = &report.watched {
        lines.spaced(said.clone());
    }
    lines
}

/// What a lifecycle command did, or would have done.
pub(crate) fn lifecycle(report: &LifecycleReport) -> Lines {
    let mut lines = Lines::default();
    // A start that declined to start anything has one thing to say, and the plan
    // underneath it is the plan it did not run. Printing that first would read as an
    // account of what happened, which is the opposite of what this report is.
    if let Some(held) = &report.held {
        lines.put(format!("{}: nothing was started — {held}", report.action));
        return lines;
    }
    if let Some(unanswered) = super::moving::unanswered(report) {
        return unanswered;
    }
    if report.rehearsed {
        lines.put("would run:");
        // Both invocations, in the order they would run. A switch that stops
        // something runs two commands, and printing one of them would make the
        // rehearsal a smaller claim than the thing it is rehearsing.
        if let Some(switched) = &report.switched {
            let stopping = switched.stop_command.as_deref().unwrap_or_default();
            lines.command(switched.stop_command_line.as_deref(), stopping);
        }
        lines.command(report.command_line.as_deref(), &report.command);
    }
    let profiles: Vec<&str> = report.plan.profiles.iter().map(String::as_str).collect();
    lines.put(format!("{}: {}", report.action, profiles.join(", ")));
    lines.extend(super::overlay::unvetted(report.unvetted.as_ref()));
    lines.extend(super::moving::offered(&report.moves));
    lines.extend(super::moving::guards(&report.guards));
    lines.extend(super::moving::rehearsed(report));

    // A run Compose did not carry out says so here rather than leaving the operator to
    // infer it from the settled services that are missing below. The exit status says
    // the same thing to a script, and the two are decided from the same field, so a
    // screen and a caller cannot come away with different accounts of one run.
    let failed = !report.rehearsed && report.status != Some(0);
    if failed {
        lines.put(unfinished(report));
        for said in report.compose_said.iter().flat_map(|said| said.lines()) {
            lines.put(format!("  {}", plain(said)));
        }
    }

    // What narrowing moved. The kept list is the point of the verb — it is the
    // promise that a download in flight was not interrupted — so it is said even
    // though, by definition, nothing happened to it.
    if let Some(switched) = &report.switched {
        lines.extend(moved(switched));
    }

    // Saying what was left out, and that it was deliberate, before the operator
    // goes looking for a service that was never going to start.
    lines.extend(left_out(&report.plan));
    lines.extend(super::left_over::left_over(report));
    lines.extend(super::left_over::still_going(&report.still_going));
    for unfenced in report.unfenced.iter().chain(&report.unegressed) {
        lines.put(format!("left out: {unfenced}"));
    }
    for unrendered in &report.unrendered {
        lines.put(unrendered.clone());
    }
    if !report.outside_fence.is_empty() {
        lines.put(format!(
            "running outside their fence, as they did before it: {}. `lemonfiber up` puts each \
             behind it.",
            plain(&report.outside_fence.join(", "))
        ));
    }
    for why in report.fencing.iter().chain(&report.rendering) {
        lines.put(format!("not asked: {why}"));
    }
    lines.extend(super::again::said(&report.created_again, report.rehearsed));
    lines.extend(super::waiting::waiting(&report.waiting));

    if let Some(condition) = report.condition {
        lines.spaced(describe(condition));
        lines.extend(show(&report.services));
    }
    lines.extend(super::first::first(&report.first));
    let said = [
        &report.secured,
        &report.forwarding,
        &report.watched,
        &report.narrowed,
    ];
    for said in said.into_iter().flatten() {
        lines.spaced(said.clone());
    }

    // Stack files the operator edited, kept as they set them rather than overwritten
    // on this run. Named with the change an upgrade would make, so the operator can
    // see what they are holding back before deciding to take it or keep theirs.
    for edit in &report.stack_edits {
        lines.spaced(format!(
            "kept {} as it is on disk — not overwritten by this version",
            edit.path
        ));
        lines.block(&edit.diff);
    }

    lines.extend(clashes(&report.port_conflicts));
    lines.extend(if failed {
        super::left_over::unsettled_before_failing(&report.unsettled)
    } else {
        super::left_over::unsettled(&report.unsettled)
    });
    lines
}

/// Host ports something else on this machine already answers on.
///
/// Said whether the start went ahead or not, and said as a fact rather than as a
/// refusal: sharing a port on purpose is the operator's business. What it buys is
/// that an operator meeting a bind failure is told who is holding the port instead
/// of going and finding out — and, on a rehearsal, is told before anything runs.
///
/// The holder is named rather than described in the opening line, because it can be
/// another Compose project or it can be a program the operator started themselves,
/// and an opening line that named one of those would be wrong about the other.
fn clashes(conflicts: &[ConflictReport]) -> Lines {
    let mut lines = Lines::default();
    if conflicts.is_empty() {
        return lines;
    }
    lines.spaced(
        "Something on this machine already answers on these ports, so these services \
         will not be able to bind:",
    );
    for clash in conflicts {
        lines.put(format!(
            "  {} wants {}, held by {}",
            clash.wanted_by, clash.port, clash.held_by
        ));
    }
    lines.spaced(
        "Move them with `lemonfiber migrate beside`, which writes a Compose file of \
         ports nothing else is using, or change the ports yourself.",
    );
    lines
}

/// What each service is doing.
pub(super) fn status(report: &StatusReport) -> Lines {
    let mut lines = Lines::default();
    lines.put(describe(report.condition));
    if !report.active_forms.is_empty() {
        lines.put(format!("running for: {}", report.active_forms.join(", ")));
    }
    lines.extend(show(&report.services));
    lines.extend(filtered(&report.filtered));
    lines.extend(super::waiting::waiting(&report.waiting));
    lines.extend(super::marked::marked(&report.marked));
    for answered in &report.nonconforming {
        lines.put(plain(&answered.said()));
    }
    lines.extend(strangers(&report.undeclared));
    lines.extend(scheduled::scheduled(&report.scheduled));
    lines
}

/// What the running forms left out, a service at a time, with what each one wanted.
fn filtered(services: &[Filtered]) -> Lines {
    let mut lines = Lines::default();
    for out in services {
        lines.put(format!(
            "left out: {} — {}",
            plain(&out.name),
            wanting(out.needs)
        ));
    }
    lines
}

/// The containers running under this project that the stack never declared.
///
/// Shown rather than left out, and shown apart rather than mixed in. An operator
/// looking at what is running is entitled to see everything running under the name
/// lemonfiber started things under, including the things lemonfiber did not start —
/// a listing that quietly dropped them would be an answer about the stack description
/// wearing the clothes of an answer about the machine. Apart, because the one thing
/// said about each of them is that nothing here knows what it is, and putting that in
/// the same column as nineteen real descriptions would read as a service whose
/// description had gone missing.
///
/// Silent where there are none, which is every ordinary stack.
fn strangers(undeclared: &[Undeclared]) -> Lines {
    let mut lines = Lines::default();
    if undeclared.is_empty() {
        return lines;
    }
    lines.spaced(format!(
        "{} container{} running under this project that the stack does not declare:",
        undeclared.len(),
        s(undeclared.len())
    ));
    for one in undeclared {
        // The name is the engine's rather than the manifest's, so it is made plain
        // before it is padded rather than after: the width has to be counted on what
        // will actually be drawn, or a container named with control characters pushes
        // every column after it out of true.
        lines.put(format!(
            "  {:<14} {:<14} {}",
            plain(&one.id),
            worded(one.state),
            one.describes
        ));
    }
    lines
}

/// A condition, as a sentence rather than as a word.
pub(super) fn describe(condition: Condition) -> &'static str {
    match condition {
        Condition::Inactive => "nothing is running",
        Condition::Degraded => "running, and something needs attention",
        Condition::Partial => "partly up",
        Condition::Active => "everything is up",
    }
}

/// What one service is doing, in the word an operator reads.
///
/// One spelling, because the screen that offers a service to act on says what it is
/// doing beside the name — and two spellings of `crash-looping` is two accounts of
/// the same container.
pub(crate) fn doing(service: &Service) -> String {
    match service.state {
        // The code is the whole reason this is not simply "stopped", so it
        // is shown rather than left for the operator to go and find.
        State::Failed => match service.exit {
            Some(code) => format!("failed ({code})"),
            None => "failed".to_owned(),
        },
        state => worded(state).to_owned(),
    }
}

/// What one state is called, with nothing of the container it belongs to.
///
/// Split out from [`doing`] because a container the stack never declared has a state
/// and no service behind it to ask for an exit code, and two spellings of
/// `crash-looping` on one screen is two accounts of the same thing.
const fn worded(state: State) -> &'static str {
    match state {
        State::Absent => "absent",
        State::Stopped => "stopped",
        State::Starting => "starting",
        State::Running => "running",
        State::Healthy => "healthy",
        State::Unhealthy => "unhealthy",
        State::CrashLooping => "crash-looping",
        State::HostManaged => "host-managed",
        State::Failed => "failed",
    }
}

/// What each service is doing, one per line, with what it is for on the end of it.
///
/// The description rides the line the operator is already reading rather than waiting
/// in a command they would have to think to run — which is the whole of what having it
/// available where a service is referenced comes to. Last on the line, because the
/// state is what somebody scanning the list is scanning for and a sentence in front of
/// it would push the column that matters off the left of their attention.
///
/// A service the stack describes with nothing gets no dash rather than an empty one:
/// the manifest requires a description of every service, so this is the fork a fork's
/// own stack takes, and a trailing punctuation mark with nothing after it reads as a
/// rendering that broke.
pub(super) fn show(services: &[Service]) -> Lines {
    let mut lines = Lines::default();
    for service in services {
        let state = doing(service);
        // The id and the name are made plain before they are padded, for the reason
        // a log line's service is: both came from a stack description somebody can
        // edit, and a width counted on characters a terminal will swallow is a column
        // that lands somewhere else than where it was measured.
        lines.put(format!(
            "  {:<14} {state:<14} {}{}",
            plain(&service.id),
            plain(&service.name),
            what_for(service)
        ));
    }
    lines
}

/// What a service is for, as the tail of the line naming it.
fn what_for(service: &Service) -> String {
    if service.describes.trim().is_empty() {
        return String::new();
    }
    format!(" — {}", service.describes)
}

#[cfg(test)]
mod tests;
