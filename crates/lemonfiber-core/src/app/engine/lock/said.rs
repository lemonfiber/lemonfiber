//! What is said of a stack another run holds, or that something of a stopped one still works on.

use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use super::{holder, left, now, Holder};
use crate::app::Ctx;
use crate::error::codes::life::ALREADY_WORKING;
use crate::error::{Problem, Remedy};
use crate::plural::s;
use crate::ports::process::{Survivor, Traced};

/// What is said when the stack is taken from a run that has gone, `traced` being what still runs
/// of what it had started and did not live to stop.
pub(super) fn abandoned(held: &Holder, traced: &Traced) -> String {
    let started = held
        .since
        .and_then(|since| UNIX_EPOCH.checked_add(Duration::from_secs(since)))
        .and_then(crate::instant::written)
        .map(|at| format!(", started {at} UTC,"))
        .unwrap_or_default();
    format!(
        "the operation that held the stack{}{started} is no longer running — taking the stack{}",
        about(&held.doing),
        going_on(traced)
    )
}

/// What is said of the programs a run that has gone had started, after that the stack is taken:
/// nothing where none of them runs.
fn going_on(traced: &Traced) -> String {
    if !traced.running.is_empty() {
        return format!(
            ". It left this running, which does not change the stack: {}",
            left::listed(&traced.running)
        );
    }
    if traced.every {
        return String::new();
    }
    MAY_GO_ON.to_owned()
}

/// What is said of them where not every process could be looked at.
const MAY_GO_ON: &str = ". What it had started may still run, and not every process here lets \
                         itself be looked at: if the stack changes by itself, look for a docker \
                         or git nobody started in what ps -A lists, and end it";

/// What is said of `left`, which could not be ended and which the claim names.
pub(super) fn waited_for(left: &[Survivor]) -> String {
    format!(
        "this could not be ended and may still run: {}. The next operation waits for it, and \
         lemonfiber status names it for as long as it runs",
        left::listed(left)
    )
}

/// What is said to an operator who has just been put in a queue.
///
/// The one sentence the spec asks a second client to be shown: that something else is
/// in progress, and that this is waiting rather than stuck.
pub(super) async fn meanwhile(ctx: &Ctx, path: &Path) -> String {
    let mut held = holder(ctx, path).await;
    let standing = ctx.seams.runner.standing(&held.left).await;
    if !standing.is_empty() {
        held.left = standing;
    }
    if !held.left.is_empty() {
        return format!("{} — waiting for it to end", still_runs(&held));
    }
    format!(
        "{} is already working on this stack{} — waiting for it to finish",
        another(&held.pid),
        about(&held.doing)
    )
}

/// What a rehearsal says where another run holds the stack: what it answers with was read
/// beside work still going on, and the run it rehearses waits for that work. Nothing where
/// everything a stopped operation left running has ended, since that run would not wait.
pub(super) async fn beside(ctx: &Ctx, path: &Path) -> Option<String> {
    let mut held = holder(ctx, path).await;
    if held.left.is_empty() {
        return Some(format!(
            "{} is working on this stack{} — what this rehearses would wait for it to finish",
            another(&held.pid),
            about(&held.doing)
        ));
    }
    held.left = ctx.seams.runner.standing(&held.left).await;
    (!held.left.is_empty()).then(|| {
        format!(
            "{} — what this rehearses would wait for it to end",
            still_runs(&held)
        )
    })
}

/// What is said where the claim at `path` could not be made to name `left`, which the next
/// operation therefore does not wait for.
pub(super) fn unnamed(path: &Path, left: &[Survivor]) -> String {
    format!(
        "this may still run of what was stopped: {}. It could not be written down at {}, so \
         end it or wait until it has ended before the stack is worked on again",
        left::listed(left),
        path.display()
    )
}

/// That an operation was stopped, and what of it may still run.
fn still_runs(held: &Holder) -> String {
    format!(
        "an operation on this stack{} was stopped, and this may still run of it: {}",
        about(&held.doing),
        left::listed(&held.left)
    )
}

/// The refusal for a stack something of a stopped operation may still work on.
fn left_at_work(path: &Path, held: &Holder, waited: Duration) -> Problem {
    Problem::new(
        ALREADY_WORKING,
        still_runs(held),
        format!(
            "Something still working on the containers would undo what this was asked to do, so \
             this one waited {} for it to end and then stopped without doing anything.",
            counted(waited.as_secs(), "second")
        ),
        Remedy::new("End it on this machine or wait until it has ended, then try again"),
    )
    .with_detail(format!("The claim is at {}.", path.display()))
}

/// What to tell an operator whose turn never came.
///
/// The three facts that decide what they do next: what is in the way, how long it has
/// been going, and how long this run gave it before saying so. Without the last one a
/// refusal that arrived five minutes after the command reads as a hang that eventually
/// admitted it, rather than as a wait that ran out.
///
/// Every word is one any surface can show. Taking the stack from a run that is gone
/// is a flag of the command line, so that surface says it beside the remedy, and the
/// remedy here is the one every surface can offer.
pub(super) async fn refusal(ctx: &Ctx, path: &Path, waited: Duration) -> Problem {
    let mut held = holder(ctx, path).await;
    if !held.left.is_empty() {
        held.left = ctx.seams.runner.standing(&held.left).await;
        return left_at_work(path, &held, waited);
    }

    Problem::new(
        ALREADY_WORKING,
        format!(
            "{} is still working on this stack{}",
            another(&held.pid),
            about(&held.doing)
        ),
        format!(
            "Two runs issuing Compose commands about the same containers leave the stack \
             in a state neither of them asked for, so this one waited {} for its turn and \
             then stopped without doing anything{}.",
            counted(waited.as_secs(), "second"),
            aged(ctx, held.since)
        ),
        Remedy::new("Wait for it to finish, then try again"),
    )
    .with_detail(format!(
        "The claim is at {}{}.",
        path.display(),
        written_by(&held.pid)
    ))
}

/// Whose work is in the way, in terms that are true of the reader.
///
/// The distinction is what a process id was being used for and never said: a claim
/// this very process wrote is another *client* of this server, which is two browser
/// tabs and nothing the operator can kill, while a claim from anywhere else is
/// another run of the program. A claim that did not say which reads as another run,
/// which is the way round that hands nobody a process id: the two things to do about
/// it — wait, or take it — are the same either way.
fn another(pid: &str) -> &'static str {
    if pid.parse::<u32>().ok() == Some(std::process::id()) {
        return "another client of this server";
    }
    "another lemonfiber run"
}

/// The operation in the way, where the claim said which.
fn about(doing: &str) -> String {
    if doing.is_empty() {
        return String::new();
    }
    format!(" ({doing})")
}

/// The process that wrote the claim, for the detail rather than for the sentence.
///
/// Kept, because the one question a process id genuinely answers — is that run still
/// there — is exactly the question somebody reaching for `--force` is asking.
fn written_by(pid: &str) -> String {
    if pid.is_empty() {
        return String::new();
    }
    format!(", written by process {pid}")
}

/// How long it has been going, where the claim said when it started.
///
/// A claim from the future is a clock that moved, not a run that has been going for a
/// negative time, so it is reported as no age at all rather than as nonsense.
fn aged(ctx: &Ctx, since: Option<u64>) -> String {
    let Some(seconds) = since.map(|since| now(ctx).saturating_sub(since)) else {
        return String::new();
    };
    format!(", {} after that one started", counted(seconds, "second"))
}

/// A count and its noun, agreeing.
pub(super) fn counted(many: u64, noun: &str) -> String {
    let counted = usize::try_from(many).unwrap_or(usize::MAX);
    format!("{many} {noun}{}", s(counted))
}
