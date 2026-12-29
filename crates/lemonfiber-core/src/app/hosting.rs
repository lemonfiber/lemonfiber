//! Handing a long-running command to this machine, and taking it back.
//!
//! Three of this product's guarantees are made by a command the terminal that
//! started it would otherwise take with it. Two of them keep running for weeks; the
//! third is a start that has to happen again at every login, which is the same
//! promise reached from the other direction. This is what makes all three survive:
//! the operating system's own service manager is asked to run the very command the
//! operator would have typed.
//!
//! Nothing here reports success from having written a file. What a reading says
//! is what the manager answered, and where the manager would not answer, that is
//! its own state and says so — because the failure this exists to remove is an
//! operator believing a guarantee is in force while nothing is keeping it.
//!
//! Installing is asked for and never arrived at. No other command reaches this,
//! and running one of the long commands does not offer it: an operator who
//! asked to guard a volume this afternoon has not asked for something on their
//! machine that starts at every login. A run-and-exit service's job is the one
//! that comes and goes by itself, with the plugin declaring it: installing that
//! plugin is the asking.

use crate::error::{Diagnose, Problem, Remedy, State};
use crate::model::{Changed, HostedCommand, Hosting, HostingReport};
use crate::ports::hosting::{Cadence, Held, Hosted, Manager, Standing};

use super::command::{Hostable, Keeping, HOSTABLE};
use super::Ctx;

pub(crate) mod jobs;
pub(crate) mod judging;
pub(crate) mod waking;
use crate::error::codes::host::{NOTHING_NAMED_TO_GUARD, NOWHERE_TO_WRITE, NO_PROGRAM};

/// What a systemd user session does not do, said before it is relied on.
const UNTIL_LOGOUT: &str = "A user service runs while you are logged in. Surviving a logout \
                            needs lingering turned on for your account, which is a setting on \
                            the account rather than on this service — lemonfiber does not turn \
                            it on for you.";

/// What to do where lemonfiber configures nothing on this platform.
const INSTEAD: &str = "lemonfiber does not configure this platform's way of starting things. \
                       Arrange it with whatever this system uses to run a program at login, \
                       naming the command exactly as it reads above.";

/// Say what is hosted, or change it and then say.
///
/// The reading is taken after the change rather than assembled from it, so what
/// is reported is what the manager holds now and never what a write claimed.
///
/// # Errors
///
/// Returns a [`Problem`] where an install or a removal could not be carried out:
/// a platform with no manager, a manager that refused, a machine that will not
/// say where it keeps its files, or a guard named against no forms.
pub(crate) async fn hosting(ctx: &Ctx, asked: Keeping) -> Result<HostingReport, Box<Problem>> {
    let changed = match asked {
        Keeping::Read => None,
        Keeping::Install { what, forms } => Some(install(ctx, what, &forms).await?),
        Keeping::Remove { what } => Some(remove(ctx, what).await?),
        Keeping::RemoveRun { service } => {
            Some(withdrawn(ctx, &crate::scheduled::job(&service)).await?)
        }
    };
    Ok(reading(ctx, changed).await)
}

/// What this machine keeps running, as it stands now.
async fn reading(ctx: &Ctx, changed: Option<Changed>) -> HostingReport {
    let manager = ctx.seams.hosting.manager();
    let mut commands = Vec::with_capacity(HOSTABLE.len());
    for what in HOSTABLE {
        commands.push(described(ctx, what).await);
    }
    let installed = super::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    for scheduled in crate::scheduled::of(ctx, &installed) {
        commands.push(runs(ctx, &scheduled.service).await);
    }
    HostingReport {
        rehearsed: false,
        manager,
        commands,
        changed,
        instruction: (!manager.configurable()).then(|| INSTEAD.to_owned()),
        caveat: matches!(manager, Manager::Systemd).then(|| UNTIL_LOGOUT.to_owned()),
    }
}

/// One command, and what stands between it and the machine.
async fn described(ctx: &Ctx, what: Hostable) -> HostedCommand {
    // The one thing a manager refuses to answer about is a platform it is not on,
    // which is a state of the machine rather than of this command.
    let (standing, held) = match ctx.seams.hosting.standing(what.name()).await {
        Err(_) => (Hosting::Unsupported, Held::absent()),
        Ok(held) => (settled(&held), held),
    };
    let forms = guards(what, &held);
    let wakes = if standing.installed() {
        judging::judged(ctx, what).await.map(|judged| judged.wakes)
    } else {
        None
    };
    HostedCommand {
        takes_forms: what.takes_forms(),
        forms,
        wakes,
        name: what.name().to_owned(),
        guarantees: what.guarantees().to_owned(),
        command: typed(what, &[]),
        standing,
        definition: held.definition,
        runs: held.runs,
        output: held.output,
        missing: held
            .program
            .filter(|program| !program.present)
            .map(|program| program.at),
    }
}

/// A run-and-exit service's job, and what stands between it and the machine.
async fn runs(ctx: &Ctx, service: &str) -> HostedCommand {
    let name = crate::scheduled::job(service);
    let (standing, held) = match ctx.seams.hosting.standing(&name).await {
        Err(_) => (Hosting::Unsupported, Held::absent()),
        Ok(held) => (settled(&held), held),
    };
    HostedCommand {
        takes_forms: false,
        forms: None,
        wakes: None,
        name,
        guarantees: crate::scheduled::guarantees(service),
        command: whole(run_arguments(service)),
        standing,
        definition: held.definition,
        runs: held.runs,
        output: held.output,
        missing: held
            .program
            .filter(|program| !program.present)
            .map(|program| program.at),
    }
}

/// Hand this machine's scheduler a job for each run-and-exit service of `installed`
/// it does not fire yet.
///
/// Best effort: a job that could not be placed is read back as not hosted, and the
/// doctor names the service nothing fires.
pub(crate) async fn runs_placed(ctx: &Ctx, installed: &[crate::plugin::Installed]) {
    if ctx.dry_run {
        return;
    }
    let (Some(program), Some(hosted)) = (ctx.settings.program.clone(), ctx.settings.hosted.clone())
    else {
        return;
    };
    for scheduled in crate::scheduled::of(ctx, installed) {
        let name = crate::scheduled::job(&scheduled.service);
        let fired = ctx
            .seams
            .hosting
            .standing(&name)
            .await
            .is_ok_and(|held| crate::scheduled::fires(&held));
        if fired {
            continue;
        }
        let _ = ctx
            .seams
            .hosting
            .place(&Hosted {
                output: hosted.join(format!("{name}.log")),
                name,
                program: program.clone(),
                arguments: run_arguments(&scheduled.service),
                about: crate::scheduled::guarantees(&scheduled.service),
                cadence: Cadence::Minutely,
                ends: true,
            })
            .await;
    }
}

/// Take back the job of each of `services` from this machine's scheduler.
pub(crate) async fn runs_withdrawn(ctx: &Ctx, services: &[String]) {
    if ctx.dry_run {
        return;
    }
    for service in services {
        let _ = ctx
            .seams
            .hosting
            .withdraw(&crate::scheduled::job(service))
            .await;
    }
}

/// The words after the program a run-and-exit service's job runs.
fn run_arguments(service: &str) -> Vec<String> {
    vec!["run".to_owned(), service.to_owned()]
}

/// Whether this machine is running one of them, rather than whether one is installed.
///
/// The two are different facts everywhere in this module, and they are different
/// here for the reason that matters most: what reads this is a promise made to a
/// household, and a definition sitting on disk that the manager is not running
/// keeps none of it. A manager that will not say is not one to promise on either,
/// so anything short of a confirmed run reads as nothing running it.
pub(crate) async fn keeping(ctx: &Ctx, what: Hostable) -> bool {
    ctx.seams
        .hosting
        .standing(what.name())
        .await
        .is_ok_and(|held| held.standing == Standing::Running)
}

/// The forms the guard `held` holds guards, where `what` is the guard and is installed.
fn guards(what: Hostable, held: &Held) -> Option<Vec<String>> {
    (what.takes_forms() && held.standing != Standing::Absent)
        .then(|| held.arguments.iter().skip(1).cloned().collect())
}

/// What the manager's answer amounts to.
pub(crate) fn settled(held: &Held) -> Hosting {
    match held.standing {
        Standing::Absent => Hosting::NotHosted,
        _ if held.orphaned() => Hosting::Orphaned,
        Standing::Running => Hosting::Hosted,
        Standing::Stopped => Hosting::Stopped,
        Standing::Unsaid => Hosting::InstalledUnverified,
    }
}

/// The command as it would be typed at a terminal.
fn typed(what: Hostable, forms: &[String]) -> String {
    whole(what.arguments(forms))
}

/// lemonfiber run with `arguments`, as it would be typed at a terminal.
fn whole(arguments: Vec<String>) -> String {
    let words: Vec<String> = std::iter::once("lemonfiber".to_owned())
        .chain(arguments)
        .collect();
    crate::shell::line(&words, crate::platform::HOST_OS)
}

/// Whether `what` ended because what it runs on was withdrawn, which it ends on.
pub(crate) fn meant_to_end(ctx: &Ctx, what: Hostable) -> bool {
    matches!(what, Hostable::Expiring) && super::arrangement::load(ctx).after().is_none()
}

/// Hand one to the machine, in place of what was installed under its name.
///
/// A guard installed again with no form named goes on guarding the forms it guarded.
async fn install(ctx: &Ctx, what: Hostable, forms: &[String]) -> Result<Changed, Box<Problem>> {
    let before = ctx.seams.hosting.standing(what.name()).await.ok();
    let forms_before = before.as_ref().and_then(|held| guards(what, held));
    let forms = match &forms_before {
        Some(before) if forms.is_empty() => before.as_slice(),
        _ => forms,
    };
    let wanted = wanted(ctx, what, forms)?;
    let forms = what.takes_forms().then(|| forms.to_vec());
    if ctx.dry_run {
        return Ok(Changed {
            name: what.name().to_owned(),
            installed: true,
            touched: Vec::new(),
            started: false,
            rehearsed: true,
            forms,
            forms_before,
        });
    }
    let placed = match ctx.seams.hosting.place(&wanted).await {
        Ok(placed) => placed,
        Err(failure) if before.is_some_and(|held| held.standing != Standing::Absent) => {
            return Err(Box::new(Problem {
                meaning: left(ctx, what).await,
                ..failure.problem()
            }))
        }
        Err(failure) => return Err(Box::new(failure.problem())),
    };
    answered(ctx, what, true);
    Ok(Changed {
        name: what.name().to_owned(),
        installed: true,
        touched: vec![placed.definition],
        started: placed.started,
        rehearsed: false,
        forms,
        forms_before,
    })
}

/// What `what`, installed before, comes to now that installing it again was refused, as the
/// manager says it stands.
async fn left(ctx: &Ctx, what: Hostable) -> String {
    let name = what.name();
    let stands = ctx.seams.hosting.standing(name).await;
    match stands.map(|held| held.standing) {
        Ok(Standing::Running) => {
            format!("What was installed for {name} before is still installed, and runs.")
        }
        Ok(Standing::Stopped | Standing::Unsaid) if what.runs_once() => {
            format!("What was installed for {name} before is still installed.")
        }
        Ok(Standing::Stopped | Standing::Unsaid) => format!(
            "What was installed for {name} before is still installed, and is not said to run. \
             While it does not, nothing here {}.",
            what.guarantees()
        ),
        Ok(Standing::Absent) | Err(_) => format!(
            "What was installed for {name} before is gone too, so nothing here {} any more.",
            what.guarantees()
        ),
    }
}

/// Take one back off the machine.
async fn remove(ctx: &Ctx, what: Hostable) -> Result<Changed, Box<Problem>> {
    let changed = withdrawn(ctx, what.name()).await?;
    if ctx.dry_run {
        return Ok(changed);
    }
    if super::targets::configured(ctx) {
        answered(ctx, what, false);
    }
    if let Some(job) = judging::job(what) {
        waking::forget(ctx, job);
    }
    Ok(changed)
}

/// Take what is installed under `name` off the machine; on a rehearsal, say what would go.
async fn withdrawn(ctx: &Ctx, name: &str) -> Result<Changed, Box<Problem>> {
    let hosting = &ctx.seams.hosting;
    let touched = if ctx.dry_run {
        let held = hosting.standing(name).await;
        let definition = held.unwrap_or_else(|_| Held::absent()).definition;
        definition.into_iter().collect()
    } else {
        let taken = hosting.withdraw(name).await;
        taken.map_err(|failure| Box::new(failure.problem()))?
    };
    Ok(Changed {
        name: name.to_owned(),
        installed: false,
        touched,
        started: false,
        rehearsed: ctx.dry_run,
        forms: None,
        forms_before: None,
    })
}

/// Keep the autostart answer in step with what was just installed or withdrawn.
///
/// Only the boot start, and only because for that one the act *is* the answer: an
/// operator who asks this machine to bring the stack back after a restart has said
/// yes, and one who takes it back off has said no. Leaving the recorded answer at yes
/// with nothing installed would be the `enabled-unverified` trap in its purest form —
/// a record saying autostart is wanted, on a machine where nothing would do it.
///
/// The other two say nothing about it. A guard on the data location and a clock on
/// requests are neither of them a statement about what should happen at a restart.
///
/// Best effort, like every other record written beside a command rather than by one:
/// the thing the operator asked for has happened either way, and a record that could
/// not be written costs the next run its knowledge of the answer rather than leaving
/// a claim that is wrong.
fn answered(ctx: &Ctx, what: Hostable, wanted: bool) {
    if !matches!(what, Hostable::Boot) {
        return;
    }
    let returning = super::autostart::load(ctx).answering(wanted);
    super::autostart::save(ctx, &returning);
}

/// What is to be installed, or why it cannot be described.
///
/// The forms are resolved against the stack before they go anywhere near a definition,
/// and refused in the words every other command refuses them in. What is written is a
/// command the manager runs at every login, so a word that names no form would be a
/// guard that fails when it is needed — and one carrying a line break or a leading dash
/// would be read by the manager or by the program as something other than a form.
fn wanted(ctx: &Ctx, what: Hostable, forms: &[String]) -> Result<Hosted, Box<Problem>> {
    if what.takes_forms() {
        if forms.is_empty() {
            return Err(Box::new(nothing_to_guard(ctx)?));
        }
        super::engine::resolved(ctx, forms)?;
    }
    let Some(program) = ctx.settings.program.clone() else {
        return Err(Box::new(no_program()));
    };
    let Some(hosted) = ctx.settings.hosted.clone() else {
        return Err(Box::new(nowhere_to_write()));
    };
    Ok(Hosted {
        name: what.name().to_owned(),
        program,
        arguments: what.arguments(forms),
        output: hosted.join(format!("{}.log", what.name())),
        about: what.guarantees().to_owned(),
        cadence: Cadence::Kept,
        ends: what.runs_once() || meant_to_end(ctx, what),
    })
}

/// The problem for a guard to be hosted against nothing, naming the forms there are.
///
/// # Errors
///
/// Where the stack that declares them cannot be read.
fn nothing_to_guard(ctx: &Ctx) -> Result<Problem, Box<Problem>> {
    let forms: Vec<String> = super::engine::forms(ctx)?
        .forms
        .into_iter()
        .map(|form| form.id)
        .collect();
    Ok(Problem::new(
        NOTHING_NAMED_TO_GUARD,
        "The guard was not told what to guard",
        "A guard stops the forms it was started against, so one started against none would \
         watch the data location and then have nothing to stop.",
        Remedy::new(format!(
            "Name the forms to guard, any of: {}",
            forms.join(", ")
        ))
        .with_detail("lemonfiber hosting install watch <form>"),
    )
    .in_state(State::Guided))
}

/// The problem for a run that cannot say where its own program is.
fn no_program() -> Problem {
    Problem::new(
        NO_PROGRAM,
        "This machine would not say where lemonfiber itself is",
        "A service names the program it runs, and one naming a guessed path would fail at \
         every login with nothing to say why.",
        Remedy::new("Run this again from an installed copy of lemonfiber rather than a piped one"),
    )
    .in_state(State::Guided)
}

/// The problem for a run with nowhere to put a hosted command's words.
fn nowhere_to_write() -> Problem {
    Problem::new(
        NOWHERE_TO_WRITE,
        "This machine would not say where lemonfiber keeps its files",
        "A hosted command has no terminal to speak in, so without somewhere to write what it \
         says, nothing it did would be readable afterwards.",
        Remedy::new("Set a home directory for this account, then install it again"),
    )
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
