//! Starting, pulling, stopping and following logs, with what each says as it goes.
//!
//! Each is dispatched; what the engine writes on the way reaches the screen through
//! the narrator the context carries, and the report follows.

use std::process::ExitCode;
use std::sync::Arc;

use lemonfiber_core::app::{
    Command, Ctx, InFlightReport, InstallsAgreed, Outcome, ReadingLogs, Waiting, dispatch,
};
use lemonfiber_core::logs::Line;
use lemonfiber_core::model::Envelope;
use lemonfiber_core::model::kind::{Kind, LOG, PULL, START};
use lemonfiber_core::ports::Narrator;
use lemonfiber_core::ports::docker::LogLine;
use lemonfiber_core::ports::narration::Silent;

use lemonfiber::cli::{RawDown, RawSwitch};

use crate::exit::{FAILURE, complain, settled};
use crate::installing::Agreed;
use crate::keyboard::{Console, Keyboard};
use crate::prompt::Answers as _;
use crate::render::downloads::interrupting;
use crate::render::stack::Doing;
use crate::render::{UNRENDERABLE, logged, render};
use crate::say::{complain, emit, say};
use crate::setup::Surface as _;
use crate::stopping::{ASK_TO_WAIT, Asking, Choice, answered, asking};

/// Read the logs through the dispatcher, each line printed through the narrator as it
/// arrives, until the stream ends.
///
/// Machine-readable output is one envelope per line rather than one document
/// containing all of them: a stream has no last element to close a document
/// with, and a consumer of `--follow --json` needs each line when it happens
/// rather than when the service stops.
pub(crate) async fn stream(
    ctx: &Ctx,
    forms: &[String],
    services: &[String],
    follow: bool,
    tail: u32,
    json: bool,
) -> ExitCode {
    let asked = Command::Logs(ReadingLogs {
        forms: forms.to_vec(),
        services: services.to_vec(),
        tail,
        follow,
    });
    match dispatch(asked, ctx).await {
        Ok(Outcome::Logs(read)) if read.lines == 0 && !json => {
            say!("no output");
            ExitCode::SUCCESS
        }
        Ok(_) => ExitCode::SUCCESS,
        Err(problem) => complain(&problem),
    }
}

/// Pull the images the forms need, showing each as it downloads.
pub(crate) async fn pull(ctx: &Ctx, forms: &[String], json: bool) -> ExitCode {
    match pull_showing(ctx, forms, json).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(code) => code,
    }
}

/// What `command` came to, or the exit its refusal was said with.
pub(crate) async fn dispatched(command: Command, ctx: &Ctx) -> Result<Outcome, ExitCode> {
    match dispatch(command, ctx).await {
        Ok(outcome) => Ok(outcome),
        Err(problem) => Err(complain(&problem)),
    }
}

/// Pull the images the forms need through the dispatcher, each line the engine writes
/// shown as it arrives through the narrator, or report why it could not run.
///
/// A rehearsal pulls nothing and renders what would be pulled.
pub(crate) async fn pull_showing(ctx: &Ctx, forms: &[String], json: bool) -> Result<(), ExitCode> {
    if !json && !ctx.dry_run {
        say!("Pulling images — usually a few minutes, and several gigabytes.");
    }
    let pulled = dispatched(
        Command::Pull {
            forms: forms.to_vec(),
        },
        ctx,
    )
    .await?;
    if ctx.dry_run {
        render(&pulled, json);
        return Ok(());
    }
    if matches!(&pulled, Outcome::Lifecycle(report) if report.status == Some(0)) {
        return Ok(());
    }
    if !json {
        complain!("\nSome images could not be pulled — check the output above.");
    }
    Err(ExitCode::from(FAILURE))
}

/// Render one line a narrated command wrote — wrapped in an envelope under `--json`,
/// indented beneath the command for a person to read.
///
/// The kind is the caller's, because a consumer filtering a `--json` stream is
/// filtering on it: a pull's lines and a start's are different things happening.
pub(crate) fn emit_line(kind: Kind, line: &str, json: bool) {
    if !json {
        say!("  {line}");
        return;
    }
    emit!(
        "{}",
        Envelope::new(kind, line)
            .to_json()
            .unwrap_or(UNRENDERABLE.to_owned())
    );
}

/// What a wait says, put where the command's own narration is already going.
///
/// The other half of the seam a streamed start has. Compose's lines arrive on a
/// channel and go out through [`emit_line`]; the wait that follows them arrives
/// through this and goes out the same way, under the same kind — a consumer
/// filtering `--json` for a start is filtering for the whole of one, and the wait
/// is the part of a start it can least afford to miss.
///
/// Who the output is for is asked rather than carried, for the reason the funnel
/// settles it once: a flag threaded to every place that might eventually print is a
/// flag that will one day be threaded wrong, and this one is reached from a context
/// built before the command is known.
pub(crate) struct Narrating;

#[async_trait::async_trait]
impl Narrator for Narrating {
    async fn say(&self, said: &str) {
        emit_line(START, said, crate::say::for_a_parser());
    }

    async fn pulled(&self, line: &str) {
        emit_line(PULL, line, crate::say::for_a_parser());
    }

    async fn logged(&self, line: &LogLine) {
        if crate::say::for_a_parser() {
            emit!(
                "{}",
                Envelope::new(LOG, &Line::from(line.clone()))
                    .to_json()
                    .unwrap_or(UNRENDERABLE.to_owned())
            );
        } else {
            say!("{}", logged(&line.service, &line.line));
        }
    }
}

/// What a command that only answers has to say beside its answer, put on the error stream where
/// that answer is the one document a script reads.
pub(crate) struct Aside;

#[async_trait::async_trait]
impl Narrator for Aside {
    async fn say(&self, said: &str) {
        complain!("{said}");
    }
}

/// Report what stopping would interrupt, and say what the operator decided about it.
///
/// Silent where nothing is coming down, which is the ordinary case — a teardown that
/// remarked on an empty queue every time would teach the operator to skip the part
/// that matters on the day it is not empty.
///
/// The question is put here and the waiting is not: an answer is what the teardown
/// carries, and a surface that sat in the loop itself would be a wait only the
/// command line could ask for.
pub(crate) async fn settle(
    ctx: &Ctx,
    forms: &[String],
    services: &[String],
    wait: bool,
    yes: bool,
) -> Choice {
    let active = coming_down(ctx, forms, services).await;
    if active.quiet() {
        return Choice::Stop;
    }
    interrupting(&active).print();

    match asking(wait, yes, Console.interactive()) {
        Asking::Settled(choice) => choice,
        Asking::Ask => answered(&Keyboard.ask(ASK_TO_WAIT)),
    }
}

/// What is coming down in what `forms` hold or in `services`, and each client there that did
/// not say.
async fn coming_down(ctx: &Ctx, forms: &[String], services: &[String]) -> InFlightReport {
    let asked = Command::InFlight {
        forms: forms.to_vec(),
        services: services.to_vec(),
    };
    match dispatch(asked, ctx).await {
        Ok(Outcome::InFlight(report)) => report,
        Ok(_) | Err(_) => InFlightReport::default(),
    }
}

/// Name each download what `outcome` read would interrupt, before the offer it is agreed to:
/// see [`stopped_by`].
pub(crate) async fn name_interrupted(ctx: &Ctx, outcome: &Outcome) {
    name_coming_down(ctx, &stopped_by(outcome)).await;
}

/// Name each download coming down in `services`, which are about to stop, and each client
/// there that did not say: nothing where there are none.
pub(crate) async fn name_coming_down(ctx: &Ctx, services: &[String]) {
    if services.is_empty() {
        return;
    }
    let active = coming_down(ctx, &[], services).await;
    if !active.quiet() {
        interrupting(&active).print();
    }
}

/// Name each download carrying out `command` interrupts that its own answer names too late:
/// what a restart starts again and what a switch leaves behind. Nothing where nobody reads
/// it, and nothing for any other command.
pub(crate) async fn name_beforehand(ctx: &Ctx, command: &Command, json: bool) {
    if json {
        return;
    }
    let active = interrupted_by(ctx, command).await;
    if !active.quiet() {
        interrupting(&active).print();
    }
}

/// What carrying out `command` interrupts, whichever of the acts that stop something it is.
pub(crate) async fn would_interrupt(ctx: &Ctx, command: &Command) -> InFlightReport {
    match command {
        Command::Down(down) => coming_down(ctx, &down.forms, &[]).await,
        Command::Halt(halt) => coming_down(ctx, &halt.forms, &halt.services).await,
        other => interrupted_by(ctx, other).await,
    }
}

/// What a restart or a switch interrupts, read before it is carried out: quiet for any
/// other command, and for a rehearsed switch, whose answer names it.
async fn interrupted_by(ctx: &Ctx, command: &Command) -> InFlightReport {
    match command {
        Command::Restart(restart) => coming_down(ctx, &restart.forms, &restart.services).await,
        Command::Switch { forms, .. } if !ctx.dry_run => {
            let read = Command::Switch {
                forms: forms.clone(),
                offer: None,
            };
            let rehearsing = ctx.clone().rehearsing().with_narrator(Arc::new(Silent));
            let services = dispatch(read, &rehearsing)
                .await
                .map(|outcome| stopped_by(&outcome))
                .unwrap_or_default();
            if services.is_empty() {
                return InFlightReport::default();
            }
            coming_down(ctx, &[], &services).await
        }
        _ => InFlightReport::default(),
    }
}

/// The services the install, the update, the removal, the start, the switch or the choice of
/// what fills a capability `outcome` read would stop, to start again or for good; none where
/// it acted or is none of them.
pub(crate) fn stopped_by(outcome: &Outcome) -> Vec<String> {
    let report = match outcome {
        Outcome::Plugins(report) => report,
        Outcome::Lifecycle(report) => {
            let left = report.switched.iter().filter(|_| report.rehearsed);
            let left = left.flat_map(|switched| switched.stopped.iter());
            return report.restarts.iter().chain(left).cloned().collect();
        }
        Outcome::Substitution(report) if !report.applied => {
            return [report.substitution.stops.clone(), report.restarts.clone()].concat();
        }
        _ => return Vec::new(),
    };
    if let Some(removal) = report.removal.as_ref().filter(|one| !one.removed) {
        return removal.interrupts.clone();
    }
    let updating = report.update.as_deref();
    let install = report
        .install
        .as_deref()
        .or(updating.map(|one| &one.install))
        .filter(|one| !one.recorded && one.reversed.is_none());
    let Some(install) = install else {
        return Vec::new();
    };
    let mut stopped = updating
        .map(|one| one.interrupts.clone())
        .unwrap_or_default();
    for one in &install.restarts {
        if !stopped.contains(one) {
            stopped.push(one.clone());
        }
    }
    stopped
}

/// Start the forms, or the services named, through the dispatcher: what the engine
/// pulls on the way is shown as it arrives through the narrator, and the report follows.
pub(crate) async fn start(
    ctx: &Ctx,
    forms: &[String],
    services: &[String],
    agreed: Option<InstallsAgreed>,
    json: bool,
) -> ExitCode {
    let command = if services.is_empty() {
        Command::Up {
            forms: forms.to_vec(),
            offer: agreed,
        }
    } else {
        Command::Start {
            forms: forms.to_vec(),
            services: services.to_vec(),
        }
    };
    match dispatch(command, ctx).await {
        Ok(outcome) => {
            if !json {
                name_interrupted(ctx, &outcome).await;
            }
            render(&outcome, json);
            settled(&outcome)
        }
        Err(problem) => complain(&problem),
    }
}

/// Announce what starting will affect, then start it, narrated as it goes.
pub(crate) async fn starting(
    ctx: &Ctx,
    forms: &[String],
    services: &[String],
    agreed: Option<InstallsAgreed>,
    json: bool,
) -> ExitCode {
    // Not announced where services are named. The announcement is about what a form
    // holds, and saying "starts eight services" before starting two of them would be
    // a sentence about a set the operator did not ask for.
    let mut answered = None;
    if services.is_empty() {
        let unanswered = Command::Up {
            forms: forms.to_vec(),
            offer: None,
        };
        answered = match answered_installs(ctx, forms, agreed, json, unanswered).await {
            Ok(answered) => answered,
            Err(code) => return code,
        };
        announce(ctx, forms, json, Doing::Starting).await;
    }
    start(ctx, forms, services, answered, json).await
}

/// Announce what stopping would affect, put the question about anything still coming
/// down, and hand the answer to the teardown.
///
/// Both happen before the teardown rather than during it: an operator who is going to
/// be told a download is at ninety per cent wants to be told while stopping is still
/// a question, not while it is already happening.
pub(crate) async fn halting(ctx: &Ctx, down: RawDown, json: bool) -> Command {
    let RawDown {
        forms,
        services,
        wait,
        yes,
    } = down;
    if services.is_empty() {
        announce(ctx, &forms, json, Doing::Stopping).await;
    }
    // Asked only where there is somebody to ask. A machine-readable run is put no
    // prompt — it has nobody to answer one, and a report not in the envelope is noise
    // on a stream something is parsing — so what it typed is what the stop gets.
    let waiting = if json {
        wait
    } else {
        settle(ctx, &forms, &services, wait, yes).await == Choice::Wait
    };
    Command::stopping(forms, services, Waiting::from(waiting))
}

/// The switch to `forms`, answering what it offers to install with the offer typed or the
/// one the operator agrees to at a terminal.
///
/// # Errors
///
/// The code to exit with where an install is on offer and nobody agreed to it, once the
/// report saying so is printed, or where the forms cannot be resolved.
pub(crate) async fn switching(
    ctx: &Ctx,
    asked: RawSwitch,
    json: bool,
) -> Result<Command, ExitCode> {
    let RawSwitch {
        forms,
        offer,
        approved,
    } = asked;
    let offer = offer.map(|offer| InstallsAgreed { offer, approved });
    let unanswered = Command::Switch {
        forms: forms.clone(),
        offer: None,
    };
    let offer = answered_installs(ctx, &forms, offer, json, unanswered).await?;
    Ok(Command::Switch { forms, offer })
}

/// The offer a start of `forms` answers: the one typed, or the one the operator agrees to
/// at a terminal, or none where nothing is on offer. Where nobody agrees, `unanswered`
/// is what is run instead: the start answering nothing, which says what is on offer.
///
/// # Errors
///
/// The code to exit with where an install is on offer and nobody agreed to it, once the
/// report saying so is printed, or where the forms cannot be resolved.
async fn answered_installs(
    ctx: &Ctx,
    forms: &[String],
    offer: Option<InstallsAgreed>,
    json: bool,
    unanswered: Command,
) -> Result<Option<InstallsAgreed>, ExitCode> {
    if offer.is_some() || ctx.dry_run {
        return Ok(offer);
    }
    let interactive = !json && Console.interactive();
    let ask = |asked: &str| Keyboard.ask(asked);
    match crate::installing::agreed(ctx, forms, &unanswered, interactive, &ask).await {
        Ok(Agreed::Nothing) => Ok(None),
        Ok(Agreed::Yes(offer)) => Ok(Some(offer)),
        Ok(Agreed::No) => Err(unstarted(ctx, unanswered, json).await),
        Err(problem) => Err(complain(&problem)),
    }
}

/// The update `asked` names, answered at the terminal where there is one and nothing of
/// the answer was typed.
///
/// # Errors
///
/// The code to exit with where the operator took nothing, once the rehearsal is shown.
pub(crate) async fn updating(
    ctx: &Ctx,
    asked: lemonfiber_core::update::run::Asked,
    json: bool,
) -> Result<Command, ExitCode> {
    crate::updating::answered(ctx, asked, json, Console.interactive(), &|question| {
        Keyboard.ask(question)
    })
    .await
}

/// A start answering nothing, which writes and starts nothing and says what is on offer.
async fn unstarted(ctx: &Ctx, unanswered: Command, json: bool) -> ExitCode {
    match dispatch(unanswered, ctx).await {
        Ok(outcome) => {
            render(&outcome, json);
            settled(&outcome)
        }
        Err(problem) => complain(&problem),
    }
}

async fn announce(ctx: &Ctx, forms: &[String], json: bool, doing: Doing) {
    if json {
        return;
    }
    if let Ok(Outcome::Preview(plan)) = dispatch(
        Command::Preview {
            forms: forms.to_vec(),
        },
        ctx,
    )
    .await
    {
        crate::render::stack::affects(&plan, doing).print();
    }
}

#[cfg(test)]
mod tests;
