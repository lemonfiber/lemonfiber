//! A command the container engine runs again where a registry refused an image for its
//! rate limit or could not resolve one pinned by its digest, and never for anything else.
//!
//! **Only on those answers.** The engine says so in its own words: `error from registry:
//! retry-after:` and the wait the registry asked for, or `failed to resolve reference` and
//! a reference carrying its digest. Those are the failures where running the same command
//! a little later is what an operator would do: a digest names one image for good, so a
//! registry that cannot resolve it now may well resolve it a moment later. Every other
//! failure is handed back the first time: running again a command that failed for another
//! reason only delays the report.
//!
//! **A bounded number of times, said as it waits.** For the rate limit, three more runs at
//! most, after [`WAITS`] or the longer wait the registry named, never longer than
//! [`LONGEST`]; where the registry is still refusing after the last, the run is refused as
//! `LIFE-16`, naming the engine's line. For a digest, three more runs at most, after
//! [`RESOLVING`]; where it is still unresolved after the last, the last run is what the
//! command came to, so the engine's own account reaches whoever reports it. Each wait is
//! said before it starts.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use crate::error::codes::life::PULL_THROTTLED;
use crate::error::{Diagnose, Problem};
use crate::ports::process::{Failure, Output};
use crate::ports::Narrator;

/// What the container engine writes before the wait a registry that refused an image for
/// its rate limit asks for.
const RATE_LIMITED: &str = "error from registry: retry-after:";

/// What the container engine writes before the quoted reference of an image it could not
/// resolve at its registry.
const UNRESOLVED: &str = "failed to resolve reference \"";

/// What a reference pinned by its digest carries.
const DIGEST: &str = "@sha256:";

/// How long before each run again of a command whose image pinned by its digest a registry
/// could not resolve: a moment first, each after it doubling.
const RESOLVING: [Duration; 3] = [
    Duration::from_secs(10),
    Duration::from_secs(20),
    Duration::from_secs(40),
];

/// How long before each run again, where the registry asks for no longer: a registry's
/// limit is counted over a minute or more, so the first wait is half a minute and each
/// after it doubles.
pub(crate) const WAITS: [Duration; 3] = [
    Duration::from_secs(30),
    Duration::from_secs(60),
    Duration::from_secs(120),
];

/// The longest a registry's own word holds a command back before one run again.
pub(crate) const LONGEST: Duration = Duration::from_secs(300);

/// Every run a command the rate limit holds back gets: the first, and one after each of
/// [`WAITS`].
const TRIES: usize = WAITS.len() + 1;

/// Every run a command whose digest is unresolved gets: the first, and one after each of
/// [`RESOLVING`].
const RESOLVES: usize = RESOLVING.len() + 1;

/// Each unit the container engine writes a wait in, with how many seconds it is.
const UNITS: [(&str, f64); 7] = [
    ("ns", 1e-9),
    ("µs", 1e-6),
    ("us", 1e-6),
    ("ms", 1e-3),
    ("s", 1.0),
    ("m", 60.0),
    ("h", 3600.0),
];

/// What runs the command once: the same command each time it is called.
pub(crate) type Running<'a> = dyn Fn() -> Pin<Box<dyn Future<Output = Result<Output, Failure>> + Send + 'a>>
    + Send
    + Sync
    + 'a;

/// Why a command run here came to no output.
#[derive(Debug)]
pub(crate) enum Unrun {
    /// The program could not be run at all.
    Program(Failure),
    /// A registry still refused an image for its rate limit after the last run, said as
    /// `LIFE-16`.
    Throttled(Box<Problem>),
}

impl Unrun {
    /// The problem a surface renders for it.
    pub(crate) fn problem(&self) -> Problem {
        match self {
            Self::Program(failed) => failed.problem(),
            Self::Throttled(problem) => (**problem).clone(),
        }
    }
}

impl std::fmt::Display for Unrun {
    fn fmt(&self, into: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Program(failed) => write!(into, "{failed}"),
            Self::Throttled(problem) => write!(into, "{} ({})", problem.summary, problem.code),
        }
    }
}

/// What `running` came to, run again while the engine says a registry refused an image
/// for its rate limit, after each of [`WAITS`] or the longer wait the registry asked for up
/// to [`LONGEST`], and while it says a registry could not resolve an image pinned by its
/// digest, after each of [`RESOLVING`]; each wait said to `narrator` first.
///
/// # Errors
///
/// Where the program could not be run at all, and where the registry still refused for its
/// rate limit after the last run.
pub(crate) async fn ran(narrator: &dyn Narrator, running: &Running<'_>) -> Result<Output, Unrun> {
    let mut output = running().await.map_err(Unrun::Program)?;
    let (mut limited, mut unresolved) = (WAITS.into_iter(), RESOLVING.into_iter());
    loop {
        let wait = if let Some(asked) = refused(&output) {
            let Some(step) = limited.next() else {
                break;
            };
            let wait = step.max(asked.min(LONGEST));
            narrator
                .say(&format!(
                    "A registry refused an image for its rate limit, so lemonfiber waits {} s \
                     and tries again ({} of {TRIES})",
                    wait.as_secs(),
                    TRIES - limited.len()
                ))
                .await;
            wait
        } else if !output.succeeded() && (pinned(&output.stderr) || pinned(&output.stdout)) {
            let Some(wait) = unresolved.next() else {
                return Ok(output);
            };
            narrator
                .say(&format!(
                    "A registry could not resolve an image pinned by its digest, so lemonfiber \
                     waits {} s and tries again ({} of {RESOLVES})",
                    wait.as_secs(),
                    RESOLVES - unresolved.len()
                ))
                .await;
            wait
        } else {
            return Ok(output);
        };
        tokio::time::sleep(wait).await;
        output = running().await.map_err(Unrun::Program)?;
    }
    match line(&output) {
        Some(said) => Err(Unrun::Throttled(Box::new(spent(said)))),
        None => Ok(output),
    }
}

/// Whether `line` is one the engine writes for a refusal [`ran`] runs a command again for.
pub(crate) fn decides(line: &str) -> bool {
    line.contains(RATE_LIMITED) || pinned(line)
}

/// Whether `printed` says the engine could not resolve an image pinned by its digest.
fn pinned(printed: &str) -> bool {
    printed.split(UNRESOLVED).skip(1).any(|after| {
        after
            .split('"')
            .next()
            .is_some_and(|reference| reference.contains(DIGEST))
    })
}

/// The wait a registry that refused an image for its rate limit asked for, where `output`
/// failed and the engine says one did; no wait where it named one in no unit of [`UNITS`].
fn refused(output: &Output) -> Option<Duration> {
    if output.succeeded() {
        return None;
    }
    throttled(&output.stderr).or_else(|| throttled(&output.stdout))
}

/// The wait a registry that refused an image for its rate limit in `printed` asked for,
/// nothing where none refused one, and no wait where it named one in no unit of [`UNITS`].
pub(crate) fn throttled(printed: &str) -> Option<Duration> {
    let (_, after) = printed.split_once(RATE_LIMITED)?;
    Some(wait(after.trim_start()).unwrap_or(Duration::ZERO))
}

/// The wait `said` starts with, written as the container engine writes one: amounts each
/// followed by its unit, as `1m30s` or `871.419µs`.
fn wait(said: &str) -> Option<Duration> {
    let mut rest = said.split([',', ' ', '"', '\\']).next()?;
    let mut seconds = 0.0;
    while !rest.is_empty() {
        let (amount, after) =
            rest.split_at(rest.find(|c: char| !(c.is_ascii_digit() || c == '.'))?);
        let (unit, next) = after.split_at(
            after
                .find(|c: char| c.is_ascii_digit())
                .unwrap_or(after.len()),
        );
        let each = UNITS.iter().find(|(named, _)| *named == unit)?.1;
        seconds += amount.parse::<f64>().ok()? * each;
        rest = next;
    }
    Duration::try_from_secs_f64(seconds).ok()
}

/// The line of `output` the engine said the rate limit in.
fn line(output: &Output) -> Option<&str> {
    output
        .stderr
        .lines()
        .chain(output.stdout.lines())
        .find(|line| line.contains(RATE_LIMITED))
        .map(str::trim)
}

/// The refusal of a run the registry still refused after every try, naming the engine's
/// line `said`.
fn spent(said: &str) -> Problem {
    Problem::declared(
        PULL_THROTTLED,
        format!("A registry refused an image for its rate limit {TRIES} times, so nothing more was started"),
    )
    .with_detail(said.to_owned())
}

#[cfg(test)]
mod tests;
