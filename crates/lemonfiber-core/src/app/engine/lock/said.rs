//! What a run is told that meets another one holding the stack.

use std::path::Path;
use std::time::Duration;

use super::{holder, now};
use crate::app::Ctx;
use crate::error::{Problem, Remedy};
use crate::plural::s;

/// What is said to an operator who has just been put in a queue.
///
/// The one sentence the spec asks a second client to be shown: that something else is
/// in progress, and that this is waiting rather than stuck.
pub(super) async fn meanwhile(ctx: &Ctx, path: &Path) -> String {
    let held = holder(ctx, path).await;
    format!(
        "{} is already working on this stack{} — waiting for it to finish",
        another(&held.pid),
        about(&held.doing)
    )
}

/// What a rehearsal says where another run holds the stack: what it answers with was read
/// beside work still going on, and the run it rehearses waits for that work.
pub(super) async fn beside(ctx: &Ctx, path: &Path) -> String {
    let held = holder(ctx, path).await;
    format!(
        "{} is working on this stack{} — what this rehearses would wait for it to finish",
        another(&held.pid),
        about(&held.doing)
    )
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
    let held = holder(ctx, path).await;

    Problem::new(
        crate::app::ALREADY_WORKING,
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
pub(super) fn about(doing: &str) -> String {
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
