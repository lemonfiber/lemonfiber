//! The `lemonfiber` binary — the surfaces, over one core.
//!
//! This crate is the only one that renders. It turns input into a command,
//! hands it to the core, and renders what comes back; it makes no decisions of
//! its own, which is why the same request behaves identically whether it arrived
//! as a subcommand, a keypress or an HTTP route.

use std::io::IsTerminal as _;
use std::process::ExitCode;
use std::time::Duration;

use clap::Parser;
use lemonfiber::cli::{
    Cli, Mending, RawDoctor, RawLogs, RawPass, RawSetup, RawSpace, RawStopSeeding, RawUi, RawUp,
    Request,
};
use lemonfiber_core::app::restore::{Consent, Kept};
use lemonfiber_core::app::{
    dispatch, Command, Ctx, InstallsAgreed, Outcome, Restoring, SetupAction,
};
use lemonfiber_platform::ending::{Ending, Listening};
use tokio::runtime::Builder;
use tokio::sync::oneshot::{channel, Sender};

mod acting;
mod authoring;
mod context;
mod dashboard;
mod engine;
mod exit;
mod installing;
mod keyboard;
mod listening;
mod logs;
mod pane;
mod passing;
mod prompt;
mod render;
mod repair;
mod say;
mod setup;
mod stopping;
mod terminal;
mod translate;
mod ui;
mod updating;

use crate::say::{complain, say};
use context::{context, here};
use engine::{halting, pull, starting, stream, switching};
use exit::{complain, no_config_home, settled, USAGE};
use keyboard::{Console, Keyboard};
use prompt::SetupFlags;
use render::render;
use render::walkthrough::{Narrating as WalkNarrating, Quiet};
use setup::{greeting, setting_up};
use translate::{
    bundling, configuration, diagnosing, hosting, household, invitation, letting, quality,
    removing, restarting, traced, wiring,
};

/// Logs as a screen, or logs as a stream.
///
/// Different answers to the same request, and only one of them can have the
/// terminal — so which it is has to be settled before either starts.
async fn read_logs(ctx: &Ctx, asked: RawLogs, json: bool) -> ExitCode {
    let RawLogs {
        services,
        form,
        follow,
        watch,
        tail,
    } = asked;
    if watch {
        terminal::watching(ctx, &form, &services, tail).await
    } else {
        stream(ctx, &form, &services, follow, tail, json).await
    }
}

/// Where a walk's steps go while it runs.
///
/// A run whose whole answer is a JSON document must not have prose interleaved into
/// it: a consumer parsing that stream would be handed something that is not a
/// document. So a machine-readable walk is narrated to nobody, and the report at
/// its end is the whole of what it says.
fn walking(json: bool) -> std::sync::Arc<dyn lemonfiber_core::walkthrough::Narrator> {
    if json {
        std::sync::Arc::new(Quiet)
    } else {
        std::sync::Arc::new(WalkNarrating)
    }
}

/// A restore, which is the same command asked twice.
///
/// The first asks what the archive holds and overwrites nothing; the second
/// overwrites. An operator at a shell is present for both, so this makes both and
/// prints the listing between them — which is the same pair of answers a browser
/// gets as two requests, with the operator's decision in the gap.
///
/// A first answer that refuses ends the run: there is nothing to be shown, and
/// asking again would only produce the same refusal after the operator had been
/// told once.
async fn restoring(ctx: &Ctx, archive: Kept, repoint: bool, json: bool) -> ExitCode {
    let looking = Command::Restore(Restoring {
        archive: archive.clone(),
        repoint,
        consent: Consent::List,
    });
    match dispatch(looking, ctx).await {
        Ok(outcome) => render(&outcome, json),
        Err(problem) => return complain(&problem),
    }
    // Standing consent rather than a name for the listing just printed. The two
    // commands are one run over one look, so there is no gap for the archive to
    // move in — which is exactly what the operator who typed the agreement in
    // advance was agreeing to.
    let doing = Command::Restore(Restoring {
        archive,
        repoint,
        consent: Consent::Standing,
    });
    match dispatch(doing, ctx).await {
        Ok(outcome) => {
            render(&outcome, json);
            settled(&outcome)
        }
        Err(problem) => complain(&problem),
    }
}

/// What the environment says about this terminal's character set.
///
/// Read here rather than deeper in, because this is the edge: what a locale means
/// is decided in [`crate::say`] where a test can reach it, and only this knows
/// where the locale came from. The same division the log viewer makes over
/// `NO_COLOR`.
///
/// Read in the order POSIX reads it: a specific override, then the character
/// category, then the general setting.
fn locale() -> Option<String> {
    ["LC_ALL", "LC_CTYPE", "LANG"]
        .into_iter()
        .find_map(|name| std::env::var(name).ok().filter(|said| !said.is_empty()))
}

/// A repairing run, each repair it offers put to whoever is at this keyboard. With
/// nowhere to keep its own files there is nothing to repair against.
async fn repairing(ctx: &Ctx, mending: Mending, json: bool) -> ExitCode {
    if here().is_none() {
        return no_config_home();
    }
    repair::run(ctx, mending, std::sync::Arc::new(Keyboard), json).await
}

/// A context that narrates each step, as a walk-through wants and a script does not.
///
/// Named because it is the one piece of context-building long enough to push the arm
/// that needs it onto three lines, and `main` has no room to spare.
fn narrating(ctx: Ctx, json: bool) -> Ctx {
    ctx.with_steps(walking(json))
}

/// What a bare `lemonfiber` says: where setup stands, or the plain pointer when there is
/// nowhere to keep its files and so nothing to report on.
async fn greeted(ctx: Ctx) -> ExitCode {
    let Some(paths) = here() else {
        // With nowhere to keep its files there is nothing to offer and nothing to point
        // at, so the plain pointer is the only honest thing left.
        say!("lemonfiber — run `lemonfiber --help` to see what it can do");
        return ExitCode::SUCCESS;
    };
    // Boxed: a first run holds the whole of its state across its waits.
    Box::pin(greeting(ctx, &paths, &Console)).await
}

/// The diagnosis a `doctor` run asked for, or the code a repairing one ended with.
///
/// Repairing is its own errand: it looks, offers, acts and looks again, and renders what
/// became of each — not one value from dispatch — so it ends here, and the code it ended
/// with comes back as the error. A plain run falls through to the diagnosis and changes
/// nothing.
async fn doctoring(ctx: &Ctx, asked: RawDoctor, json: bool) -> Result<Command, ExitCode> {
    if asked.mending.acts() {
        return Err(repairing(ctx, asked.mending, json).await);
    }
    diagnosing(asked.only.as_deref(), asked.disruptive, asked.accept).map_err(ExitCode::from)
}

/// A start of forms or of services, streamed as it runs.
async fn brought_up(ctx: &Ctx, up: RawUp, json: bool) -> ExitCode {
    let RawUp {
        forms,
        services,
        offer,
        approved,
        ..
    } = up;
    let agreed = offer.map(|offer| InstallsAgreed { offer, approved });
    starting(ctx, &forms, &services, agreed, json).await
}

/// A translation that may refuse, taken or reported.
///
/// Four arms of the table below wrote the same three lines around a translation that can
/// come back a usage error, and the repetition is what put the table past what a
/// function may be. A macro rather than a function because what it does on a refusal is
/// leave [`carried_out`], which nothing it calls can do for it.
macro_rules! taken {
    ($translated:expr) => {
        match $translated {
            Ok(command) => command,
            Err(code) => return ExitCode::from(code),
        }
    };
}

/// What naming `forms` asks: what forms there are where it names none, and what the ones
/// named would come to otherwise.
fn forming(forms: Vec<String>) -> Command {
    if forms.is_empty() {
        Command::Forms
    } else {
        Command::Preview { forms }
    }
}

/// The account of the disk, answered with `agreement` where it was, of the categories `only`
/// names.
const fn spaced(agreement: Option<String>, only: Vec<String>) -> Command {
    Command::Space(lemonfiber_core::app::Reclaiming { agreement, only })
}

/// How long what this run was doing is given to be stopped once it was told to end.
const LET_GO: Duration = Duration::from_secs(10);

/// Carry out what was asked, and where this process is told to end meanwhile, stop
/// everything it started and give back the stack before it ends as it was told to.
fn main() -> ExitCode {
    let runtime = match Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(why) => {
            say::complained(&format!("lemonfiber could not start: {why}"));
            return ExitCode::from(exit::FAILURE);
        }
    };
    let (tell, told) = channel();
    let entered = runtime.enter();
    let listening = Listening::begun(std::io::stderr().is_terminal());
    drop(entered);
    runtime.spawn(heard(listening, tell));
    let ended = runtime.block_on(async {
        tokio::select! {
            code = Box::pin(carried_out()) => Ok(code),
            Ok(ending) = told => Err(ending),
        }
    });
    match ended {
        Ok(_) => drop(runtime),
        Err(_) => runtime.shutdown_timeout(LET_GO),
    }
    if let Ok(closing) = Builder::new_current_thread().enable_all().build() {
        closing.block_on(lemonfiber_core::app::given_back());
    }
    ended.unwrap_or_else(|ending: Ending| {
        ending.take();
        ExitCode::from(ending.code())
    })
}

/// Pass on that this process is to end, and end it at once where it is told a second time or
/// is waiting for somebody at its keyboard, which nothing else can end.
async fn heard(mut listening: Listening, tell: Sender<Ending>) {
    let ending = listening.told().await;
    if keyboard::waiting() {
        at_once(ending);
    }
    let _ = tell.send(ending);
    at_once(listening.told().await);
}

/// End this process as it was told to.
fn at_once(ending: Ending) -> ! {
    ending.take();
    std::process::exit(i32::from(ending.code()))
}

/// Carry out what the command line asks, and answer with the code it ends with.
async fn carried_out() -> ExitCode {
    // Settled before anything is printed, because it decides how everything is.
    say::settle(locale().as_deref());
    let mut cli = Cli::parse();
    // And who it is for, which decides the same for every failure without any of
    // the twenty-six places that report one having to be told.
    say::settle_audience(cli.json);
    // And where this run keeps lemonfiber's own files, before anything has asked.
    // Both paths below build a context, and a context reads the settings out of one
    // of these directories, so this has to be settled in front of both of them.
    context::settle_roots(&mut cli);

    let Some(request) = cli.command else {
        return greeted(context(cli.stack_dir.take(), cli.dry_run, cli.force).await).await;
    };

    let mut ctx = context(cli.stack_dir.take(), cli.dry_run, cli.force).await;

    let command = match request {
        // Streaming is not a value that arrives once, so it does not become a
        // command and does not go through dispatch. It still goes through the
        // core, which is the part that matters.
        Request::Logs(asked) => return read_logs(&ctx, asked, cli.json).await,
        // Long-running, and still a value that arrives once: what a guard produces
        // is one report, at the end. So it goes through dispatch like everything
        // that answers, and the waiting is the command's rather than this file's.
        Request::Watch { forms } => Command::Watch { forms },
        Request::Upkeep => Command::Upkeep,
        Request::Hosting { action } => hosting(action),
        // Asking where setup stands is a value that arrives once, so unlike the
        // conversation below it goes through dispatch like every other question.
        Request::Setup { flags } if flags.status => Command::Setup(SetupAction::Where),
        // Setup itself is a conversation and then a stack coming up, not a value
        // that arrives once, so like streaming and watching it runs its own way.
        // It takes the context by value because it rewrites the settings mid-run,
        // and is boxed because that context is held across every wait.
        //
        // Narrated because setup ends by offering the walk: the offer is put at a
        // terminal, so what the walk says has a terminal to say it to.
        Request::Setup { flags } => {
            return Box::pin(setup_from(narrating(ctx, cli.json), flags)).await;
        }
        Request::Version => Command::Version,
        // Naming nothing asks what forms there are; naming one asks what it would
        // come to. Two questions about the same subject, so one word answers both.
        Request::Forms { forms } => forming(forms),
        // Starting and stopping both say what they will affect first. Restarting does
        // not: it affects what is running rather than what a form holds — a restart of
        // one named service touches one service — so "starts eight services" before it
        // would be a sentence about the wrong set.
        // A start at a login has nobody watching it, so unlike the one below it has
        // nothing to stream to and nothing to announce — and what it starts is not in
        // the request at all. It goes through dispatch like every other value that
        // arrives once.
        Request::Up(RawUp { at_boot: true, .. }) => Command::AtBoot,
        Request::Up(up) => return brought_up(&ctx, up, cli.json).await,
        Request::Down(down) => halting(&ctx, down, cli.json).await,
        // Not announced beforehand the way starting is. A switch's own report is the
        // announcement — what stopped, what started, and what was left alone — and
        // saying "starts eight services" first would name the wrong set twice over.
        Request::Switch(asked) => taken!(switching(&ctx, asked, cli.json).await),
        Request::Restart(asked) => restarting(asked),
        Request::Run { service, now } => Command::Run { service, now },
        // A pull is watched as it happens rather than waited on in silence, so like
        // streaming and watching it runs its own way instead of through dispatch.
        Request::Pull { forms } => return pull(&ctx, &forms, cli.json).await,
        Request::Ps { forms } => Command::Status { forms },
        Request::Config { action } => configuration(action),
        Request::Migrate { action } => Command::Migrate(translate::migrating(action.as_ref())),
        Request::Alerts { action } => taken!(translate::alerts(action)),
        Request::Quality(action) => taken!(quality(action)),
        Request::Subtitles(action) => taken!(translate::subtitles(action)),
        Request::Doctor(asked) => taken!(doctoring(&ctx, asked, cli.json).await),
        Request::Plugin { read } => match taken!(translate::plugin(read)) {
            translate::Under::Dispatched(command) => keyed(&mut ctx, command, cli.json),
            translate::Under::Published(read) => return for_an_author(&ctx, read, cli.json).await,
        },
        Request::Trace(asked) => traced(&asked.term, asked.season, asked.search),
        // Narrated for minutes and then one report, so the report goes through
        // dispatch and the narration goes wherever the surface is listening. A run
        // whose whole answer is a JSON document must not have prose interleaved
        // into it, so a machine-readable run listens with nobody.
        //
        // The term is taken as words so it can be typed unquoted; joined back into
        // the title as said, and nothing named at all asks to be suggested
        // something.
        Request::Walkthrough { item } => {
            ctx = ctx.with_steps(walking(cli.json));
            translate::walked(&item)
        }
        // Naming a word says what it means and naming none lists them, and both are
        // answered from a table compiled into the binary rather than from a stack.
        Request::Explain { word } => return explaining(&ctx, &word, cli.json, cli.dry_run).await,
        Request::Household { whom, action } => taken!(household(whom, action)),
        Request::Held { whom, shelf } => taken!(translate::held(whom, shelf)),
        Request::Watching(asked) => taken!(translate::watching(asked)),
        Request::History => Command::History,
        Request::Undo { at } => Command::Undo { run: Some(at) },
        Request::Stuck => Command::Stuck,
        Request::Boot => Command::Boot,
        Request::Beside(asked) => translate::beside(asked),
        Request::Copying => Command::Copying,
        Request::Queue { action } => translate::queue(action),
        Request::FrontDoor => Command::FrontDoor(lemonfiber_core::app::Doorway::default()),
        Request::Stack => Command::Stack,
        Request::Settled => Command::Settled,
        Request::News => Command::News,
        Request::Companion(asked) => translate::paired(&asked),
        Request::Catalogue => Command::Catalogue,
        Request::Wiring { fill } => wiring(fill),
        Request::Settings { change } => translate::settings(change, &keyboard::entered),
        Request::Outbound => Command::Outbound,
        Request::Provenance => Command::Provenance,
        Request::Credentials(asked) => translate::credentials(asked),
        Request::Stored => Command::Stored,
        Request::Clients => Command::Clients,
        Request::Invite { name, allowance } => invitation(name, allowance),
        Request::Reissue { name } => Command::Reissue { name },
        Request::Remove { name, offer } => taking_out(name, offer),
        Request::Forget { confirm } => Command::Forget { confirm },
        Request::Uninstall(asked) => removing(asked),
        Request::Space(RawSpace { offer, only }) => spaced(offer, only),
        Request::StopSeeding(RawStopSeeding { download, offer }) => letting(download, offer),
        Request::Bandwidth(asked) => translate::sharing(asked),
        Request::Downloads(asked) => translate::pausing(&asked),
        Request::Key(asked) => translate::keyed(asked),
        Request::DeviceKey(asked) => taken!(translate::device_keyed(&asked)),
        Request::PushEndpoint(asked) => translate::pushing(asked),
        Request::Notify(asked) => translate::notifying(asked, &|name| std::env::var(name).ok()),
        Request::Seed => Command::Seed,
        Request::Adopt => Command::Adopt,
        Request::Reset { offer } => resetting(offer),
        // Which of the two was named is the whole of what tells them apart, and clap
        // has already refused a run that named neither — which is the only place
        // somebody can be told what the two objects are while they are still typing.
        Request::Update { object } => match translate::moving(object) {
            Command::Update(asked) => taken!(engine::updating(&ctx, asked, cli.json).await),
            other => other,
        },
        Request::Backup { service } => Command::Backup { service },
        Request::Support(asked) => bundling(asked),
        // The web surface holds the process until it is stopped, and answers many
        // requests rather than producing one value, so like the dashboard and the
        // log viewer it runs its own way instead of through dispatch. It takes the
        // context by value because every request it answers reaches through it.
        Request::Ui(asked) => return serving(ctx, asked).await,
        Request::Pass(RawPass { config, listen }) => {
            return passing::answering(&config, listen).await
        }
        // A restore is the one request that is the same command twice: what it
        // would overwrite, and then the overwrite. Both are dispatched, so what
        // an operator is shown before it happens is the command's own answer
        // rather than this surface's rendering of one.
        //
        // Naming no archive asks which there are, the fork `forms` and `explain`
        // take on their own word: a surface that has to name one cannot know the
        // names in advance, and the browser cannot look in the directory at all.
        Request::Restore {
            archive: Some(archive),
            repoint,
        } => return restoring(&ctx, Kept::At(archive), repoint, cli.json).await,
        Request::Restore { archive: None, .. } => Command::Archives,
    };

    answered(command, &ctx, cli.json).await
}

/// Taking `name` out of the household, under what the operator agreed to.
fn taking_out(name: String, offer: Option<String>) -> Command {
    Command::Remove {
        name,
        agreement: agreed(offer),
    }
}

/// Putting back what was changed, under what the operator agreed to.
fn resetting(offer: Option<String>) -> Command {
    Command::Reset {
        agreement: agreed(offer),
    }
}

/// What an operator agreed to, where they named anything at all.
fn agreed(offer: Option<String>) -> Option<String> {
    offer.filter(|named| !named.trim().is_empty())
}

/// Put a published document in front of a plugin author, and end with its code.
async fn for_an_author(
    ctx: &Ctx,
    read: lemonfiber_core::app::authoring::Document,
    json: bool,
) -> ExitCode {
    match authoring::published(ctx, read, json).await {
        Ok(lines) => {
            lines.print();
            ExitCode::SUCCESS
        }
        Err(problem) => complain(&problem),
    }
}

/// The app this binary serves a browser.
///
/// Declared beside the stack in `cli`, so both embedded trees are named in one
/// place and a test outside this binary can read what it carries. See
/// `.docs/architecture/embedded-stack.md` for the shape it arrives in.
pub(crate) const EMBEDDED_APP: Option<lemonfiber_core::frontend::Source> = Some(
    lemonfiber_core::frontend::Source::Embedded(&lemonfiber::carried::APP),
);

/// A plugin verb's command, its run able to ask the operator at this keyboard for a
/// value only they have.
///
/// A recipe's input missing from the command line is asked for at a terminal, and a run
/// whose answer is a JSON document is a script's, with nobody to ask. Set for the plugin
/// verbs alone: the web interface is served from a context too, and a request it
/// carries is never answered from the keyboard of whoever started it.
fn keyed(ctx: &mut Ctx, command: Command, json: bool) -> Command {
    if !json {
        ctx.asking = std::sync::Arc::new(Keyboard);
    }
    command
}

/// Serve the web interface until the operator stops the process.
///
/// What ends the loop is a dependency rather than a choice made inside it, so the
/// surface can be started, asked something, and stopped, in a test. A real run is
/// handed a signal that never arrives.
async fn serving(ctx: Ctx, asked: RawUi) -> ExitCode {
    ui::run(
        ctx,
        asked.into(),
        std::sync::Arc::new(Keyboard),
        EMBEDDED_APP,
        Box::pin(std::future::pending()),
    )
    .await
}

/// Say what a word means, or list what there is to ask about, and record what this
/// operator has been told.
///
/// Kept apart from the fall-through in [`carried_out`] by the record it writes: an
/// explanation a person read is recorded, and one a script fetched is not. A word
/// with no entry is refused by the core through the same error model as everything
/// else, so it carries a code and a way forward rather than being this one
/// command's private way of saying no.
///
/// The word is taken as words so it can be typed unquoted, and joined back into the
/// term as said.
async fn explaining(ctx: &Ctx, word: &[String], json: bool, rehearsing: bool) -> ExitCode {
    let said = word.join(" ");
    let command = if word.is_empty() {
        Command::Glossary
    } else {
        Command::Explain { word: said.clone() }
    };
    let outcome = match dispatch(command, ctx).await {
        Ok(outcome) => outcome,
        Err(problem) => return complain(&problem),
    };
    render(&outcome, json);
    // A rehearsal changes nothing, which this record is not exempt from. And a
    // script fetching the text is not a person learning the word: recording a
    // machine's lookup would quietly stop explaining it to the operator who never
    // made one. A listing teaches no one word, so there is none to record.
    if !word.is_empty() && !say::for_a_parser() {
        context::remember(&[said.as_str()], rehearsing);
    }
    settled(&outcome)
}

/// Say what starting these forms will start, before it starts.
///
/// Carry the command out and say what came back.
///
/// The exit code is the outcome's own, so what a run reports and what it exits with
/// cannot disagree.
async fn answered(command: Command, ctx: &Ctx, json: bool) -> ExitCode {
    match dispatch(command, ctx).await {
        Ok(outcome) => {
            if !json {
                engine::name_interrupted(ctx, &outcome).await;
            }
            render(&outcome, json);
            if let Outcome::Credentials(inventory) = &outcome {
                if let Some(why) = exit::unshown(inventory) {
                    say::complained(&why);
                }
            }
            settled(&outcome)
        }
        Err(problem) => complain(&problem),
    }
}

/// Run setup from what the command line carried, or refuse it with a usage code.
///
/// The flags are validated before anything is applied, so a contradictory pair is a
/// mistake to name rather than a half-configured stack — the same shape as `quality`
/// below, which turns its own subcommand into a value or a code to exit with.
async fn setup_from(ctx: Ctx, raw: RawSetup) -> ExitCode {
    let flags = match SetupFlags::parse(raw) {
        Ok(flags) => flags,
        Err(message) => {
            complain!("error: {message}");
            return ExitCode::from(USAGE);
        }
    };
    let Some(paths) = here() else {
        return no_config_home();
    };
    setting_up(ctx, &paths, &Console, flags).await
}
