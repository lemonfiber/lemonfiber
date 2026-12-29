//! What setup checks before it asks, and what it starts and wires after it writes.
//!
//! The two ends of the walk that reach the machine rather than the operator: the
//! environment has to work before a single question is worth asking, and the
//! stack has to come up, and its services be connected to each other, once the
//! answers are applied.

use std::process::ExitCode;

use lemonfiber_core::app::{dispatch, Command, Ctx, Diagnosing, Outcome};
use lemonfiber_core::docker::Condition;
use lemonfiber_core::doctor::autostart::CHECK as AUTOSTART;
use lemonfiber_core::doctor::{Category, Finding, Narrowing, Overall};
use lemonfiber_core::model::DoctorReport;
use lemonfiber_core::PRODUCT;

use crate::engine::{dispatched, pull_showing};
use crate::exit::{complain, settled, PREFLIGHT};
use crate::render::{render, Lines};

use super::first_content;
use super::{door, Surface};
use crate::say::{complain, say};

/// The form setup brings up once the answers are applied.
///
/// The television form is the one the product is measured on — a fresh machine to
/// a working stack — and it is what a first run wants: an operator after only
/// movies or music switches with `up` once they are running.
const STARTER_FORM: &str = "tv";

/// Check the environment before setup asks anything.
///
/// It runs the very check `lemonfiber doctor` runs for the environment — not a
/// second copy of it — so a missing container engine and one whose daemon is down
/// are told apart and remedied here in the same words as everywhere else. A broken
/// or undetermined result stops setup before a single question is asked; a healthy
/// one passes without a word.
pub(super) async fn preflight(ctx: &Ctx) -> Result<(), ExitCode> {
    let asked = Command::Doctor(Diagnosing {
        narrowing: Narrowing::Category(Category::Environment),
        disruptive: false,
        accept: None,
    });
    let found = found(dispatched(asked, ctx).await?);

    // Whether this machine would bring the stack back after a restart is in this
    // family and is not this question. It answers `enabled-unverified` wherever a
    // Docker Desktop setting cannot be read — which is a fact about a machine that is
    // working perfectly well today — and an undetermined finding stops setup below.
    // Left in, somebody who had answered yes to autostart could not run setup again.
    // Re-summed rather than judged on the verdict that came back, because a word about
    // findings that are no longer here is not a word about these.
    let findings = gating(found);
    let report = DoctorReport {
        rehearsed: false,
        overall: Overall::of(&findings),
        findings,
    };

    if matches!(report.overall, Overall::Broken | Overall::Unknown) {
        render(&Outcome::Doctor(report), crate::say::for_a_parser());
        complain!("\nSetup needs these put right before it can go on.");
        return Err(ExitCode::from(PREFLIGHT));
    }
    Ok(())
}

/// What a diagnosis found, and nothing where the answer is not one, which leaves the
/// environment undetermined.
fn found(answered: Outcome) -> Vec<Finding> {
    match answered {
        Outcome::Doctor(report) => report.findings,
        _ => Vec::new(),
    }
}

/// The findings that decide whether setup can go on at all.
///
/// One is dropped, and it is the one whose honest answer would stop setup for a
/// reason setup is not about. Named here rather than filtered inline so the rule can
/// be read, and exercised, without standing up a machine whose Docker Desktop
/// settings cannot be read.
fn gating(findings: Vec<Finding>) -> Vec<Finding> {
    findings
        .into_iter()
        .filter(|finding| finding.check != AUTOSTART)
        .collect()
}

/// Bring the stack up, report how it settled and wire it, the last steps of a fresh
/// setup.
///
/// The images are pulled first, with their progress on screen, so the several
/// gigabytes come down where the operator can watch rather than as a silent wait
/// inside `up`. Only once they are down is the stack brought up and waited on for
/// health; a pull that failed stops here rather than starting against images that
/// never arrived. What came up is then wired, so a first run ends with services
/// that already know each other rather than with one more command to find.
///
/// Where the start would install a part this machine has never run and nobody says yes, it
/// starts nothing, and setup names the commands that go on. A run whose output is `parsed`
/// is put no question and is answered with the start's report, as `up` answers it.
pub(super) async fn start(ctx: &Ctx, surface: &dyn Surface, parsed: bool) -> ExitCode {
    started(ctx, surface, parsed)
        .await
        .unwrap_or_else(std::convert::identity)
}

/// What starting came to, or the exit a refused pull or start was said with.
async fn started(ctx: &Ctx, surface: &dyn Surface, parsed: bool) -> Result<ExitCode, ExitCode> {
    let forms = vec![STARTER_FORM.to_owned()];
    pull_showing(ctx, &forms, parsed).await?;

    let interactive = surface.interactive() && !parsed;
    let offer =
        crate::installing::answered(ctx, &forms, interactive, &|asked| surface.line(asked)).await;
    let outcome = dispatched(Command::Up { forms, offer }, ctx).await?;
    if let Some(way_on) = unstarted(&outcome).filter(|_| !parsed) {
        way_on.print();
        return Ok(settled(&outcome));
    }
    render(&outcome, parsed);
    let unfinished = wire(ctx, condition(&outcome), parsed).await;
    if parsed {
        let ended = unfinished.and_then(|unfinished| unfinished.ended);
        return Ok(ended.unwrap_or_else(|| settled(&outcome)));
    }
    for line in afterwards(ctx).await {
        say!("{line}");
    }
    if let Some(Unfinished { ended, said }) = unfinished {
        say!("\n{said}");
        return Ok(ended.unwrap_or_else(|| settled(&outcome)));
    }
    // The offer is the last thing setup does, and it needs to know what the stack
    // actually settled to — which is right here, and nowhere else afterwards.
    Ok(first_content::offer(ctx, surface, condition(&outcome), settled(&outcome)).await)
}

/// What setup says where the start installed and started nothing for want of a yes.
fn unstarted(outcome: &Outcome) -> Option<Lines> {
    match outcome {
        Outcome::Lifecycle(report) => crate::render::moving::unstarted(report),
        _ => None,
    }
}

/// What wiring at the end of setup left to be done.
#[derive(Debug)]
struct Unfinished {
    /// The exit the wiring ended with; none where nothing came up to wire, which the start
    /// answers for.
    ended: Option<ExitCode>,
    /// The last line setup says: what is not connected yet, and the command that finishes it.
    said: String,
}

/// Connect the services that came up to each other, as `seed` does, say how each
/// connection went, and answer what is left to be done where anything is.
///
/// The same command `seed` dispatches rather than a second walk of the wiring, so what
/// setup connects and what a later `seed` would are one answer, a service still starting
/// waited for as `seed` waits for it. A stack that did not start has nothing answering to
/// wire.
async fn wire(ctx: &Ctx, started: Option<Condition>, parsed: bool) -> Option<Unfinished> {
    if matches!(started, None | Some(Condition::Inactive)) {
        return Some(Unfinished {
            ended: None,
            said: format!(
                "Nothing was wired, because nothing came up. `{PRODUCT} seed` wires the \
                 services once they are running."
            ),
        });
    }
    if !parsed {
        say!("\nConnecting the services to each other.");
    }
    match dispatch(Command::Seed, ctx).await {
        Ok(outcome) => {
            render(&outcome, parsed);
            left(&outcome).map(|said| Unfinished {
                ended: Some(settled(&outcome)),
                said,
            })
        }
        Err(problem) => Some(Unfinished {
            ended: Some(complain(&problem)),
            said: format!(
                "Setup is not finished: no service is connected to another yet. Put right what \
                 is said above, then run `{PRODUCT} seed` to finish it."
            ),
        }),
    }
}

/// What a wiring left to be done and the command that finishes it, or nothing where it
/// left nothing.
fn left(outcome: &Outcome) -> Option<String> {
    let Outcome::Seed(report) = outcome else {
        return None;
    };
    let unconnected: Vec<&str> = report
        .outstanding()
        .iter()
        .map(|wiring| wiring.connection.as_str())
        .collect();
    let running: Vec<&str> = report
        .unstopped
        .iter()
        .map(|one| one.service.as_str())
        .collect();
    let what = match (unconnected.is_empty(), running.is_empty()) {
        (true, true) => return None,
        (false, _) => format!("not connected yet: {}", unconnected.join(", ")),
        (true, false) => format!("still running unclaimed: {}", running.join(", ")),
    };
    let first = if report.blocked().is_empty() {
        "Run"
    } else {
        "Settle what is refused or in conflict above, then run"
    };
    Some(format!(
        "Setup is not finished — {what}. {first} `{PRODUCT} seed` to finish it."
    ))
}

/// What setup says once the stack it started is up, in the order it says it.
///
/// Assembled rather than said as it goes, so what a first run leaves an operator
/// with is one value that can be read back rather than two calls nothing watches.
///
/// The forwarded-port cost is said here and nowhere else: setup is the moment this
/// stack was decided, and a stack that forwards no port is not broken — nothing
/// would come of repeating it on every run except an operator who skims. The
/// address comes after it, because a caveat about what this stack cannot do is
/// worth less than the answer they are about to be asked for by somebody in the
/// next room, and the last thing on the screen is the thing that gets read.
async fn afterwards(ctx: &Ctx) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(cost) = ctx
        .settings
        .port_forward
        .unforwarded_at_setup(ctx.settings.supported())
    {
        lines.push(format!("\n{cost}"));
    }
    if let Some(unlooked) = lemonfiber_core::app::unlooked(ctx).await {
        lines.push(format!(
            "\nOne thing about starting with this machine: {unlooked}. To have lemonfiber do \
             that after each restart, run: lemonfiber hosting install {}",
            lemonfiber_core::app::Hostable::Boot.name()
        ));
    }
    lines.extend(door::handed(ctx).await);
    lines
}

/// What the stack settled to, where the outcome is one a lifecycle produced.
fn condition(outcome: &Outcome) -> Option<Condition> {
    match outcome {
        Outcome::Lifecycle(report) => report.condition,
        _ => None,
    }
}

#[cfg(test)]
mod tests;
