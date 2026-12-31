//! What of lemonfiber's own this run may not open, and what goes on where there is any.
//!
//! A record that is refused is never taken for one that is not there: an act that went on would
//! decide from nothing, and keep what it decided in the record's place. So whatever acts stops
//! before it begins, a read goes on and says that it may leave something out, and the doctor
//! answers with what gives the files back, though nothing else of it could run.

use std::time::Duration;

use lemonfiber_platform::fs::Left;

use super::rehearsal::{unsettled, Rehearsal};
use super::{Command, Ctx, Outcome, Viewing};
use crate::config::store::everything_of_roots;
use crate::doctor::left_by_root::{giving_back, LeftByRootCheck};
use crate::doctor::{examine, Check, Narrowing, Verdict};
use crate::error::codes::config::LEFT_BY_ROOT;
use crate::error::{Problem, Remedy, State};

/// How long a file has to stay out of reach to be taken for one that is: another run gives what
/// it makes to its owner a moment after it made it.
const SETTLED: Duration = Duration::from_millis(100);

/// What of root's among lemonfiber's own this run may not open.
async fn refused(ctx: &Ctx) -> Vec<Left> {
    let check = LeftByRootCheck::of(ctx);
    let first = check.refused();
    if first.is_empty() {
        return first;
    }
    tokio::time::sleep(SETTLED).await;
    let still = check.refused();
    first
        .into_iter()
        .filter(|one| still.iter().any(|left| left.at == one.at))
        .collect()
}

/// Whether `command` leaves everything as it is. Serving the surface reads how it is served and
/// then acts for whoever asks it to.
fn reads(command: &Command) -> bool {
    match command {
        Command::Served(_) => false,
        Command::Viewing(
            Viewing::Title { .. }
            | Viewing::PartWay { .. }
            | Viewing::Channels { .. }
            | Viewing::Guide { .. },
        ) => true,
        other => other.asked().rehearsal == Rehearsal::Reads,
    }
}

/// Hold `command` to acting only where this run may open everything of lemonfiber's own, and say
/// of a read that it may leave something out where it may not. The doctor says it itself.
///
/// # Errors
///
/// Where `command` acts and there is such a file.
pub(super) async fn held_to(command: &Command, ctx: &Ctx) -> Result<(), Box<Problem>> {
    if unsettled(command) || matches!(command, Command::Doctor(_)) {
        return Ok(());
    }
    let refused = refused(ctx).await;
    if refused.is_empty() {
        return Ok(());
    }
    if reads(command) {
        ctx.narrator.say(LEFT_OUT).await;
        return Ok(());
    }
    Err(Box::new(stopped(&refused)))
}

/// What a read says where some of what it reads could not be opened.
const LEFT_OUT: &str = "some of lemonfiber's own files belong to root and could not be read, so \
                        this may leave something out: lemonfiber doctor says which, and how to \
                        give them back";

/// Why an act stopped before it began, over the files `refused`.
fn stopped(refused: &[Left]) -> Problem {
    let named: Vec<String> = refused
        .iter()
        .map(|left| left.at.display().to_string())
        .collect();
    let mut remedies = giving_back(refused).into_iter();
    let problem = Problem::new(
        LEFT_BY_ROOT,
        "Some of lemonfiber's own files belong to root and could not be read",
        "Nothing has been changed. Something run with sudo left them there, in a directory that \
         belongs to somebody else, so this run cannot tell what they hold, and going on would \
         write over it.",
        remedies.next().unwrap_or_else(everything_of_roots),
    );
    remedies
        .chain([everything_of_roots()])
        .fold(problem, Problem::or_try)
        .in_state(State::Guided)
        .with_detail(named.join("\n"))
}

/// `answered`, or, where `doctor` was asked and could not answer over what this run may not open,
/// what it finds of that alone.
///
/// # Errors
///
/// Where `answered` is an error and the doctor has nothing to say of it.
pub(super) async fn or_told(
    ctx: &Ctx,
    doctor: bool,
    answered: Result<Outcome, Box<Problem>>,
) -> Result<Outcome, Box<Problem>> {
    if !doctor || answered.is_ok() {
        return answered;
    }
    let check = LeftByRootCheck::of(ctx);
    let by_root = answered.as_ref().is_err_and(|why| why.code == LEFT_BY_ROOT);
    if !by_root && check.refused().is_empty() {
        return answered;
    }
    let checks: [Box<dyn Check>; 1] = [Box::new(check)];
    let report = examine(&checks, &Narrowing::Suite).await;
    let mut verdicts = report.findings.iter().map(|one| &one.verdict);
    if verdicts.any(|one| matches!(one, Verdict::Fail(_))) {
        Ok(Outcome::Doctor(report))
    } else {
        answered
    }
}

#[cfg(test)]
mod tests;
