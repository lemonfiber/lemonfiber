//! The dashboard's own loop: what a key asks for, and what becomes of an action.
//!
//! The deciding half of all of it is [`crate::acting`]'s, and what a snapshot looks
//! like is [`crate::dashboard`]'s. What is here is the wire between them, and the
//! one thing neither of them can do: hold the process open until an action it began
//! has finished.

use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_core::app::dashboarding::Early as FirstWave;
use lemonfiber_core::app::surfacing::Answer as Surfaced;
use lemonfiber_core::app::Surfacing;
use lemonfiber_core::app::{dispatch, Command, Ctx, Outcome};
use lemonfiber_core::dashboard::Snapshot;
use lemonfiber_core::stack::Source;
use lemonfiber_core::walkthrough::{Line as Step, Narrator};
use lemonfiber_error::Problem;

use super::screen::{drawing, read_keyboard, Screen};
use crate::acting::{meaning, Acting, Wanted};
use crate::exit::complain;
use crate::say::{complain, say};

/// How often the screen gathers afresh, read from the screen rather than chosen
/// here: the browser shows the same dashboard and must not be a minute behind
/// this one. Gathered again only once the last gather finished, so a stack that
/// takes three seconds to answer refreshes every three rather than queueing work
/// it will never catch up on.
use lemonfiber_core::dashboard::TICK;

/// A narrator that puts each of a walk's steps on the screen that asked for it.
///
/// The same shape the web surface's own narrator has, and for the same reason: a
/// step is said on whatever thread the walk is running on, and this screen is drawn
/// on another. Sending it and moving on is the whole of the wire — what a step reads
/// as is [`crate::render::walkthrough`]'s, and what becomes of one is
/// [`crate::acting`]'s.
struct Stepping(tokio::sync::mpsc::UnboundedSender<Step>);

impl Narrator for Stepping {
    fn said(&self, line: &Step) {
        let _ = self.0.send(line.clone());
    }
}

/// What this run does once the screen is given back.
enum After {
    /// Ends, which is what leaving has always meant.
    Nothing,
    /// Starts the web surface on the terminal it has just handed over, with what
    /// the screen was asked for before it closed.
    Serve(crate::ui::Asked),
}

/// What a context is built from, kept for the surface that will want one of its own.
///
/// Kept rather than the context itself because the context is shared with the tasks
/// the loop starts the moment it begins, and the web surface takes one by value.
struct Rebuilding {
    /// Which stack is being operated.
    stack: Source,
    /// Whether this run changes anything.
    dry_run: bool,
    /// Whether this run takes a claim another one left behind.
    force: bool,
}

/// Run the dashboard until the operator leaves it.
///
/// The terminal is given back before anything is waited on, so an action still with
/// the core is finished on an ordinary screen where what it came to reads like any
/// other command's answer — and so is the web surface, whose announcement is eleven
/// lines an operator has to be able to read and copy.
pub(super) async fn shown(ctx: Ctx) -> ExitCode {
    let again = Rebuilding {
        stack: ctx.stack,
        dry_run: ctx.dry_run,
        force: ctx.force,
    };
    let mut screen = match Screen::open() {
        Ok(screen) => screen,
        // A terminal that will not go into raw mode is not a fault in the stack,
        // and saying so beats a blank screen.
        Err(err) => {
            complain!("error: this terminal cannot show the dashboard: {err}");
            return ExitCode::FAILURE;
        }
    };
    let (outcome, unfinished, after) = run(&mut screen, ctx).await;
    drop(screen);
    finishing(unfinished).await;
    match after {
        After::Nothing => outcome,
        After::Serve(asked) => serving(again, asked).await,
    }
}

/// Start the web surface on the terminal this screen has just given back.
///
/// With a context of its own, read afresh rather than carried over: the screen that
/// has just closed can put an archive back over the settings, and a surface serving
/// the ones this run started with would be answering out of a file that is no longer
/// on the disk.
///
/// The four choices `lemonfiber ui` offers were made at the screen that has just
/// closed, since afterwards there is nowhere to make them — so they are carried
/// here rather than decided here, which is where they would be untested. The
/// password one is answered on this terminal rather than at that screen, for the
/// reason a port typed there is bound here: reading a secret is the one thing a
/// screen drawing every typed line into a box cannot do.
async fn serving(again: Rebuilding, asked: crate::ui::Asked) -> ExitCode {
    let stack = match again.stack {
        Source::External(path) => Some(path.to_path_buf()),
        Source::Embedded(_) => None,
    };
    let ctx = crate::context::context(stack, again.dry_run, again.force).await;
    crate::ui::run(
        ctx,
        asked,
        std::sync::Arc::new(crate::keyboard::Keyboard),
        crate::EMBEDDED_APP,
        Box::pin(std::future::pending()),
    )
    .await
}

/// What the screen shows: the first wave where one is in, or else the last gather.
fn showing<'a>(
    early: Option<&'a Snapshot>,
    gathered: Option<&'a Snapshot>,
) -> Option<&'a Snapshot> {
    early.or(gathered)
}

/// The loop itself, with the terminal already in hand.
///
/// What a key *means* is [`crate::acting`]'s and so is every decision that follows
/// from it; what is here is the doing of it — reading the keyboard, handing a
/// command to the dispatcher, and putting the answer back. An action runs as a task
/// of its own beside the gather, so a teardown that takes a minute never holds up
/// either the screen or the next keypress.
///
/// Every way out of the loop leaves by the same door, because each of them can be
/// taken with an action still running: a key, a keyboard that has ended, and a screen
/// that stopped accepting output alike. What comes back beside the exit code is what
/// is left to wait for.
async fn run(screen: &mut Screen, ctx: Ctx) -> (ExitCode, Option<Unfinished>, After) {
    // A walk says its steps through the context it runs under, so this gives it one
    // that says them here. The sending end lives in that context for as long as the
    // loop holds it, so the receiving end never closes under the loop.
    let (steps, mut said) = tokio::sync::mpsc::unbounded_channel();
    let ctx = Arc::new(ctx.with_steps(Arc::new(Stepping(steps))));
    let (keys, mut typed) = tokio::sync::mpsc::channel(16);
    let reader = std::thread::spawn(move || read_keyboard(&keys, meaning));

    let mut gathered: Option<Snapshot> = None;
    let (firsts, mut first) = tokio::sync::mpsc::unbounded_channel();
    let mut early: Option<Snapshot> = None;
    // Read here rather than deeper in, because this is the edge: what a run explains
    // is decided where a test can reach it, and only this knows where the answer
    // came from. The same division the log viewer makes over the same question.
    let mut acting = Acting::opened();
    if !crate::render::glossary::wanted() {
        acting = acting.without_explanations();
    }
    let mut refreshing = gathering(&ctx, false, Duration::ZERO, &firsts);
    // The one thing this screen is waiting on the core for — an action or a read —
    // held rather than sent down a channel for two reasons. One at a time is the
    // screen's own rule, so a second replaces the first and the answer nobody is
    // waiting for is dropped with it. And leaving has to wait for the *action*
    // rather than for whatever answered first, which a shared channel cannot say.
    let mut carrying: Option<tokio::task::JoinHandle<Answer>> = None;
    let mut asking: Option<tokio::task::JoinHandle<Answer>> = None;
    // Every way out carries what is still running away with it, because each of them
    // can be taken with an action in flight.
    let (outcome, leaving, after) = loop {
        if let Some(snapshot) = showing(early.as_ref(), gathered.as_ref()) {
            if let Err(err) = screen.draw(snapshot, &acting) {
                break (
                    complain(&drawing("dashboard", &err.to_string())),
                    acting.staying_for(),
                    After::Nothing,
                );
            }
        }
        tokio::select! {
            // Whichever arrives first. A refresh in flight never holds up a key,
            // which is the difference between a screen that feels alive and one
            // that ignores you for three seconds at a time.
            key = typed.recv() => match key {
                None => break (ExitCode::SUCCESS, acting.staying_for(), After::Nothing),
                Some(press) => match acting.pressed(&press) {
                    Wanted::Leave => break (ExitCode::SUCCESS, acting.staying_for(), After::Nothing),
                    Wanted::Serve(asked) => {
                        break (ExitCode::SUCCESS, acting.staying_for(), After::Serve(asked))
                    }
                    Wanted::Nothing => {}
                    Wanted::Aside(said) => {
                        let shown = screen.aside(&said);
                        if shown.is_ok() {
                            let _ = typed.recv().await;
                        }
                        if let Err(err) = shown.and_then(|()| screen.again()) {
                            break (
                                complain(&drawing("dashboard", &err.to_string())),
                                acting.staying_for(),
                                After::Nothing,
                            );
                        }
                    }
                    Wanted::Gather => {
                        refreshing.abort();
                        // Asked for by hand, so every panel is read afresh rather
                        // than only the ones whose pace has come round.
                        refreshing = gathering(&ctx, true, Duration::ZERO, &firsts);
                    }
                    // Opening them is the asking, so what was opened is recorded.
                    Wanted::Words => {
                        if let Some(snapshot) = showing(early.as_ref(), gathered.as_ref()) {
                            let area = screen.area();
                            super::learned(&crate::dashboard::showing(snapshot), area, ctx.dry_run);
                        }
                    }
                    Wanted::Ask(command) => {
                        if let Some(earlier) = asking.replace(carry(command, Arc::clone(&ctx))) {
                            earlier.abort();
                        }
                    }
                    Wanted::Carry(command) => carrying = Some(carry(command, Arc::clone(&ctx))),
                    Wanted::Weigh(command) => carrying = Some(weigh(command, Arc::clone(&ctx))),
                    // Aborted rather than asked to stop: there is nothing to ask,
                    // and a run abandoned at its next await point is exactly what
                    // this command's own interruption leaves behind at a shell —
                    // which is also what the web does to it when the name it was
                    // answered with is given back.
                    Wanted::Stop => {
                        if let Some(running) = carrying.take() {
                            running.abort();
                        }
                    }
                }
            },
            read = &mut refreshing => {
                if let Ok(Some(fresh)) = read {
                    // The services and the door go to the screen's own state as well
                    // as to the panels, because the lists that name a service and the
                    // code a key opens are built from what the panels are already
                    // showing rather than from a read of their own.
                    acting.landed(&fresh);
                    gathered = Some(fresh);
                    while first.try_recv().is_ok() {}
                    early = None;
                }
                refreshing = gathering(&ctx, false, TICK, &firsts);
            }
            shown = first.recv() => {
                if let Some(snapshot) = shown {
                    acting.landed(&snapshot);
                    early = Some(snapshot);
                }
            }
            told = super::finished(&mut asking) => {
                asking = None;
                if let Some(told) = told {
                    acting.told(told);
                }
            }
            done = super::finished(&mut carrying) => {
                carrying = None;
                if let Some(done) = done {
                    acting.came_to(done);
                }
            }
            // A walk's steps, each as it becomes true. Nothing is drawn between one
            // and the next beyond the frame at the top of the loop, which is the
            // whole point of them arriving one at a time.
            step = said.recv() => {
                if let Some(line) = step {
                    acting.stepped(&line);
                }
            }
        }
    };
    refreshing.abort();
    if let Some(asked) = asking {
        asked.abort();
    }
    drop(typed);
    let _ = reader.join();
    (outcome, unfinished(leaving, carrying), after)
}

/// What carrying out an action came to.
type Answer = Result<Outcome, Box<Problem>>;

/// An action still with the core when the screen was given back.
struct Unfinished {
    /// What the operator is told is being waited on, and why.
    said: String,
    /// The task carrying it out.
    carrying: tokio::task::JoinHandle<Answer>,
}

/// What is left to wait for once the screen is given back, or nothing.
///
/// The words are what says this is an action rather than a read. A read is carried
/// the same way and claims nothing, so a screen left with one outstanding has nothing
/// to stay for and says nothing about it.
fn unfinished(
    said: Option<String>,
    carrying: Option<tokio::task::JoinHandle<Answer>>,
) -> Option<Unfinished> {
    Some(Unfinished {
        said: said?,
        carrying: carrying?,
    })
}

/// Wait for an action the operator left running, and say what it came to.
///
/// On an ordinary terminal, the alternate screen already handed back. Waited on
/// rather than dropped, because this process is the one that claimed the stack and
/// [`lemonfiber_core::app::engine`] gives the claim back at the end of the operation
/// — returning out of `main` first would cancel the task at its await and leave the
/// claim on disk naming a process that has gone.
///
/// What it came to is printed in the words the command line gives for the same run.
/// The exit code is the dashboard's own, as it is for an action that failed while the
/// operator was still watching it.
async fn finishing(unfinished: Option<Unfinished>) {
    let Some(unfinished) = unfinished else {
        return;
    };
    say!("{}", unfinished.said);
    match unfinished.carrying.await {
        // A dashboard is drawn for a person, so what it leaves behind is prose.
        Ok(Ok(outcome)) => crate::render::render(&outcome, false),
        Ok(Err(problem)) => {
            let _ = complain(&problem);
        }
        Err(_) => (),
    }
}

/// Hand one command to the dispatcher, on a task of its own.
///
/// A task rather than an await, because a start or a teardown takes minutes — and a
/// read reaches the services over the network — while the screen has to go on
/// gathering and answering keys throughout. The gather beside it is a task for the
/// same reason.
///
/// It outlives the screen but not the process: there is no daemon to hand it to, and
/// the run that claimed the stack is the only one that gives the claim back.
fn carry(command: Command, ctx: Arc<Ctx>) -> tokio::task::JoinHandle<Answer> {
    tokio::spawn(async move { dispatch(command, &ctx).await })
}

/// Read what carrying out `command` would interrupt, on a task of its own as [`carry`] does.
fn weigh(command: Command, ctx: Arc<Ctx>) -> tokio::task::JoinHandle<Answer> {
    tokio::spawn(async move {
        let read = crate::engine::would_interrupt(&ctx, &command).await;
        Ok(Outcome::InFlight(read))
    })
}

/// Gather afresh after `delay`, sending what the fast sources answered to `firsts`
/// where some source is slower.
///
/// The core carries forward what the last gather read, so a source that answered a
/// moment ago and did not this time leaves its figure standing; `now`, asked for by
/// hand, reads every panel afresh. The look owes nobody anything: the run serving the
/// web surface is the one that wakes phones and tells back-ends of a new alert.
fn gathering(
    ctx: &Arc<Ctx>,
    now: bool,
    delay: Duration,
    firsts: &tokio::sync::mpsc::UnboundedSender<Snapshot>,
) -> tokio::task::JoinHandle<Option<Snapshot>> {
    let handing: Arc<dyn FirstWave> = Arc::new(Firsts(firsts.clone()));
    let ctx = ctx.as_ref().clone().with_early(handing);
    tokio::spawn(async move {
        tokio::time::sleep(delay).await;
        match dispatch(Command::Surface(Surfacing::Glance { now }), &ctx).await {
            Ok(Outcome::Surfaced(Surfaced::Dashboard(snapshot))) => Some(*snapshot),
            _ => None,
        }
    })
}

struct Firsts(tokio::sync::mpsc::UnboundedSender<Snapshot>);

impl FirstWave for Firsts {
    fn first(&self, snapshot: Snapshot) {
        let _ = self.0.send(snapshot);
    }
}
