//! What of lemonfiber's own this run may not open, and what goes on where there is any.
//!
//! A record that is refused is never taken for one that is not there: an act that went on would
//! decide from nothing, and keep what it decided in the record's place. So whatever acts stops
//! before it begins, a read goes on and says that it may leave something out, and the doctor
//! answers with what gives the files back, though nothing else of it could run.

use std::path::PathBuf;
use std::time::Duration;

use super::rehearsal::{unsettled, Rehearsal};
use super::{Command, Ctx, Outcome};
use crate::doctor::left_by_root::LeftByRootCheck;
use crate::doctor::{examine, Check, Narrowing};
use crate::error::codes::config::LEFT_BY_ROOT;
use crate::error::{Problem, Remedy, State};

/// How long a file has to stay out of reach to be taken for one that is: another run gives what
/// it makes to its owner a moment after it made it.
const SETTLED: Duration = Duration::from_millis(100);

/// Each file of root's among lemonfiber's own that this run may not open.
async fn refused(ctx: &Ctx) -> Vec<PathBuf> {
    let check = LeftByRootCheck::of(ctx);
    let first = check.refused();
    if first.is_empty() {
        return first;
    }
    tokio::time::sleep(SETTLED).await;
    let still = check.refused();
    first.into_iter().filter(|at| still.contains(at)).collect()
}

/// Whether `command` leaves everything as it is. Serving the surface reads how it is served and
/// then acts for whoever asks it to.
fn reads(command: &Command) -> bool {
    command.asked().rehearsal == Rehearsal::Reads && !matches!(command, Command::Served(_))
}

/// Hold `command` to acting only where this run may open everything of lemonfiber's own, and say
/// of a read that it may leave something out where it may not; whether there is such a file and
/// `command` is the doctor, which is to say so.
///
/// # Errors
///
/// Where `command` acts and there is such a file.
pub(super) async fn held_to(command: &Command, ctx: &Ctx) -> Result<bool, Box<Problem>> {
    if unsettled(command) {
        return Ok(false);
    }
    let refused = refused(ctx).await;
    if refused.is_empty() {
        return Ok(false);
    }
    if matches!(command, Command::Doctor(_)) {
        return Ok(true);
    }
    if reads(command) {
        ctx.narrator.say(LEFT_OUT).await;
        return Ok(false);
    }
    Err(Box::new(stopped(&refused)))
}

/// What a read says where some of what it reads could not be opened.
const LEFT_OUT: &str = "some of lemonfiber's own files belong to root and could not be read, so \
                        this may leave something out: lemonfiber doctor says which, and how to \
                        give them back";

/// Why an act stopped before it began, over the files `refused`.
fn stopped(refused: &[PathBuf]) -> Problem {
    let named: Vec<String> = refused.iter().map(|at| at.display().to_string()).collect();
    Problem::new(
        LEFT_BY_ROOT,
        "Some of lemonfiber's own files belong to root and could not be read",
        "Nothing has been changed. lemonfiber was run with sudo and left them there, so this run \
         cannot tell what they hold, and going on would write over it.",
        Remedy::new(
            "Let the doctor look: it names each of them, with the one command that gives them back",
        )
        .with_detail("lemonfiber doctor"),
    )
    .in_state(State::Guided)
    .with_detail(named.join("\n"))
}

/// `answered`, or, where the doctor was asked and could not answer over files this run may not
/// open, what it finds of those alone.
///
/// # Errors
///
/// Where `answered` is an error and the doctor has nothing to say of it.
pub(super) async fn or_told(
    ctx: &Ctx,
    refused: bool,
    answered: Result<Outcome, Box<Problem>>,
) -> Result<Outcome, Box<Problem>> {
    if !refused || answered.is_ok() {
        return answered;
    }
    let checks: [Box<dyn Check>; 1] = [Box::new(LeftByRootCheck::of(ctx))];
    Ok(Outcome::Doctor(examine(&checks, &Narrowing::Suite).await))
}

#[cfg(test)]
mod tests;
