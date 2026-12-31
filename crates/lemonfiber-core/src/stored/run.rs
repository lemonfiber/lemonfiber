//! What this machine keeps of lemonfiber's, and taking it off.
//!
//! Two errands over one answer. Listing touches nothing; forgetting removes the two
//! directories everything sits under and says what went. Both answer with the same
//! shape, because what is agreed to has to be what was read — a removal that
//! summarised what a listing had said in different words would be a second account
//! of the same thing, and the operator would be agreeing to the summary.
//!
//! Nothing happens without the agreement, and a rehearsal is not one. `--dry-run`
//! reaches here as a run that changes nothing, which is what it means everywhere
//! else; it reports what a confirmed run would take rather than taking it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::config::paths::Paths;
use crate::error::{Code, Problem, Remedy, State};
use crate::held::switching::Place;
use crate::platform::HOST_OS;
use crate::ports::docker::Lifecycle;
use crate::project::entry::{CONFIGURATION_TREE, MOUNT_TREE};
use crate::stored::{last_of_it, stored, Job, Left, Removal, Service, Stored};
use crate::uninstall::{in_place, Backups, Unseen};

use crate::app::hosting::jobs;
use crate::app::{engine, Ctx, Outcome};
use crate::error::codes::gone::ANOTHER_READING;
use crate::error::codes::kept::{IN_USE, JOB_STAYS, NOWHERE_KNOWN, USE_UNKNOWN};

/// The refusals of a removal that a client branches on.
pub const REFUSALS: [Code; 3] = [IN_USE, JOB_STAYS, USE_UNKNOWN];

/// What forgetting is called where it holds the stack.
const FORGET: &str = "forget";

/// What lemonfiber keeps on this machine, listed and not touched.
///
/// # Errors
///
/// Returns a [`Problem`] where this run could not resolve where its own files go,
/// which is the one thing a listing cannot answer around.
pub(crate) async fn listing(ctx: &Ctx) -> Result<Stored, Box<Problem>> {
    Ok(standing(ctx, layout(ctx)?, Removal::NotAsked).await)
}

/// What is kept as it stands now: with each service's own files, and which services run.
async fn standing(ctx: &Ctx, paths: &Paths, removal: Removal) -> Stored {
    let running = running(ctx).await;
    let is_unseen = running.is_none() && removal != Removal::NotAsked;
    let listed = Stored {
        services: services(paths),
        jobs: hosted(ctx).await,
        unseen: is_unseen.then(|| in_place::unseen(&ctx.settings.project)),
        running,
        ..stored(paths, removal)
    };
    let listed = match crate::uninstall::run::backups(ctx).filter(|left| left.alone) {
        Some(left) => only(left, listed),
        None => listed,
    };
    Stored {
        agreement: is_unseen.then(|| naming(&listed)),
        ..listed
    }
}

/// What `listed` names itself: eight hexadecimal digits over every directory, file and service it
/// says would go, each with where it lies, and every job with whether it stays, or that the jobs
/// could not be read.
fn naming(listed: &Stored) -> String {
    let mut words: Vec<&str> = listed.roots.iter().map(|root| root.at.as_str()).collect();
    for kept in &listed.kept {
        words.extend([kept.what.as_str(), kept.at.as_str()]);
    }
    for service in &listed.services {
        words.push(&service.service);
        words.extend(service.at.iter().map(String::as_str));
    }
    if listed.jobs.is_none() {
        words.push("jobs not read");
    }
    for job in listed.jobs.iter().flatten() {
        words.extend([job.name.as_str(), job.what.as_str()]);
        words.push(job.kept.as_deref().unwrap_or_default());
    }
    let only = listed.only_backups.as_ref();
    words.extend(only.map(|left| left.at.as_str()));
    crate::agreement::over(&words)
}

/// Each job this machine keeps running for lemonfiber, or nothing where they cannot be read.
async fn hosted(ctx: &Ctx) -> Option<Vec<Job>> {
    let standing = jobs::standing(ctx).await.ok()?;
    let told = standing.into_iter().map(|job| Job {
        name: job.name,
        what: job.what,
        kept: job.elsewhere,
    });
    Some(told.collect())
}

/// What is `listed`, but for every file that is not there any more: the backups are all
/// that is `left` of those, and all there is where no job of this installation stands.
fn only(left: Backups, listed: Stored) -> Stored {
    let hosting = listed.jobs.iter().flatten().any(|job| job.kept.is_none());
    Stored {
        kept: listed
            .kept
            .into_iter()
            .filter(|kept| kept.at == left.at)
            .collect(),
        roots: listed
            .roots
            .into_iter()
            .filter(|root| Path::new(&left.at).starts_with(&root.at))
            .collect(),
        backup: last_of_it(&left),
        only_backups: (!hosting).then_some(left),
        ..listed
    }
}

/// Each service with files of its own beneath the stack this build carries, by name.
pub(crate) fn services(paths: &Paths) -> Vec<Service> {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for tree in [CONFIGURATION_TREE, MOUNT_TREE] {
        for entry in std::fs::read_dir(paths.stack().join(tree))
            .into_iter()
            .flatten()
            .flatten()
        {
            if in_place::holds_only(&entry.path()) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let service = match name.rsplit_once('.') {
                Some((service, _)) if Place::is_ours(&name) => service.to_owned(),
                _ => name,
            };
            found
                .entry(service)
                .or_default()
                .push(entry.path().display().to_string());
        }
    }
    found
        .into_iter()
        .map(|(service, at)| Service { service, at })
        .collect()
}

/// Each service of the project that runs, is paused or restarts, by name, or nothing where
/// the engine does not say.
pub(crate) async fn running(ctx: &Ctx) -> Option<Vec<String>> {
    let held = ctx.seams.engine.list(&ctx.settings.project).await.ok()?;
    let mut running: Vec<String> = held
        .into_iter()
        .filter(|container| {
            matches!(
                container.lifecycle,
                Lifecycle::Running | Lifecycle::Paused | Lifecycle::Restarting
            )
        })
        .map(|container| container.service)
        .collect();
    running.sort();
    Some(running)
}

/// What [`forget`] answers with, asked as a command asks it.
///
/// # Errors
///
/// As [`forget`] refuses.
pub(crate) async fn forgotten(
    ctx: &Ctx,
    confirm: bool,
    unseen: Option<String>,
) -> Result<Outcome, Box<Problem>> {
    let done = forget(ctx, confirm, unseen.as_deref()).await;
    done.map(Outcome::Stored)
}

/// Remove everything lemonfiber keeps on this machine, or say what that would be.
///
/// # Errors
///
/// Returns a [`Problem`] where this run could not resolve where its own files go, where
/// another run holds the stack for longer than this one waits, where a service still runs,
/// where a run of one on its schedule does not end in time, and where a job would not come
/// off this machine, before any file goes. Where the engine does not say whether a service runs it
/// is refused too, unless `unseen` names exactly the listing that stands.
pub(crate) async fn forget(
    ctx: &Ctx,
    confirm: bool,
    unseen: Option<&str>,
) -> Result<Stored, Box<Problem>> {
    let paths = layout(ctx)?.clone();
    if !(confirm || unseen.is_some()) || ctx.dry_run {
        return Ok(standing(ctx, &paths, Removal::Unconfirmed).await);
    }
    let claim = engine::claimed(ctx, FORGET).await?;
    let rested = match crate::app::scheduled::rested(ctx, &claim, FORGET, None).await {
        Ok(rested) => rested,
        Err(refused) => {
            engine::released(claim).await;
            return Err(refused);
        }
    };
    let before = standing(ctx, &paths, Removal::Unconfirmed).await;
    if let Some(running) = before.running.as_ref().filter(|names| !names.is_empty()) {
        engine::released(claim).await;
        return Err(Box::new(in_use(running)));
    }
    if let Err(refused) = agreed(&before, unseen) {
        engine::released(claim).await;
        return Err(refused);
    }
    if let Err(stays) = unhosted(ctx).await {
        engine::released(claim).await;
        return Err(stays);
    }
    let places = if before.unseen.is_some() {
        in_place::places(ctx, &paths.stack())
    } else {
        BTreeSet::new()
    };
    let roots = [paths.config_dir(), paths.data_dir()].map(Path::to_path_buf);
    drop(rested);
    let erased = engine::erased(ctx, &claim, roots.into(), None).await;
    let mut gone = Vec::new();
    let mut left = Vec::new();
    let mut stood_in = Vec::new();
    for (at, outcome) in in_place::left(&paths.stack(), &places, &ctx.settings.project) {
        let at = at.display().to_string();
        match outcome {
            Ok(()) => stood_in.push(at),
            Err(why) => left.push(Left { at, why }),
        }
    }
    let unseen = before.unseen.clone().map(|unseen| Unseen {
        in_place: stood_in,
        ..unseen
    });
    engine::released(claim).await;
    for (root, outcome) in erased {
        match outcome {
            Ok(()) if before.roots.iter().all(|kept| Path::new(&kept.at) != root) => {}
            Ok(()) => gone.push(root.display().to_string()),
            Err(fault) => left.push(Left {
                at: root.display().to_string(),
                why: fault.message,
            }),
        }
    }
    Ok(Stored {
        removal: Removal::Done { gone, left },
        unseen,
        ..before
    })
}

/// Whether what `before` lists may go: where the engine did not say whether a service runs, only
/// under the name of that very listing, which a name that is given has to be in any case.
///
/// # Errors
///
/// The refusal where it may not.
fn agreed(before: &Stored, unseen: Option<&str>) -> Result<(), Box<Problem>> {
    let standing = naming(before);
    match unseen {
        Some(given) if given != standing => Err(Box::new(another_listing())),
        None if before.running.is_none() => Err(Box::new(use_unknown(before, &standing))),
        None | Some(_) => Ok(()),
    }
}

/// The refusal for a name that is not the one the listing goes by as it stands.
fn another_listing() -> Problem {
    Problem::new(
        ANOTHER_READING,
        "That agreement was given for another listing of what lemonfiber keeps here",
        "Nothing was removed. The name of a listing stands for every directory, file, service and \
         job on it. What is kept on this machine now is not what was agreed to, so removing it \
         would remove something nobody was shown.",
        Remedy::new("Read what would go now, then agree to it by the name it gives")
            .with_detail("lemonfiber forget"),
    )
    .in_state(State::Guided)
}

/// The refusal for a removal while nothing says whether a service still runs, `listed` being what
/// would go and `agreement` its name.
fn use_unknown(listed: &Stored, agreement: &str) -> Problem {
    let services: Vec<&str> = listed
        .services
        .iter()
        .map(|one| one.service.as_str())
        .collect();
    let theirs = if services.is_empty() {
        String::new()
    } else {
        format!(
            ", and each service's own files, its settings, accounts and history among them: {}",
            services.join(", ")
        )
    };
    Problem::new(
        USE_UNKNOWN,
        "Docker does not answer, so lemonfiber cannot tell whether a service still runs",
        format!(
            "Nothing was removed. A service that runs would go on writing to files that are being \
             removed. What goes is lost for good: everything lemonfiber keeps on this machine, \
             its backups too{theirs}."
        ),
        Remedy::new("Start Docker, then ask for the removal again")
            .with_detail("lemonfiber forget --confirm"),
    )
    .or_try(
        Remedy::new("Or remove it all the same, which is an answer of its own").with_detail(
            format!(
                "lemonfiber forget --unseen {}",
                crate::shell::typed(agreement, HOST_OS)
            ),
        ),
    )
    .in_state(State::Guided)
}

/// Take each job this installation put on this machine off it.
///
/// # Errors
///
/// The refusal for the first that would not come off, and where they could not be read:
/// once everything kept is gone, nothing here could name it any more.
async fn unhosted(ctx: &Ctx) -> Result<(), Box<Problem>> {
    let standing = jobs::standing(ctx).await.map_err(|why| {
        let summary = "The jobs this machine keeps running for lemonfiber could not be read";
        Box::new(stays(summary, &[], "lemonfiber hosting").with_detail(why))
    })?;
    let mut off = Vec::new();
    for job in standing.into_iter().filter(jobs::Job::ours) {
        if let Err(why) = jobs::taken_off(ctx, &job.name).await {
            let summary = format!("The job {} could not be taken off this machine", job.name);
            let refusal = stays(&summary, &off, &job.by_hand()).with_detail(why);
            return Err(Box::new(refusal));
        }
        off.push(job.name);
    }
    Ok(())
}

/// The refusal for a removal that would leave a job behind, having taken `off` those before
/// it, with the `command` that shows what stands in the way.
fn stays(summary: &str, off: &[String], command: &str) -> Problem {
    let already = if off.is_empty() {
        String::new()
    } else {
        format!(
            " Taken off already: {}. To put one back: lemonfiber hosting install <name>.",
            off.join(", ")
        )
    };
    Problem::new(
        JOB_STAYS,
        summary,
        format!(
            "It would go on starting at every login on a machine without lemonfiber's settings, \
             and nothing left here could name it. No file was removed.{already}"
        ),
        Remedy::new("Have it taken off, then ask for the removal again").with_detail(command),
    )
    .in_state(State::Guided)
}

/// The refusal for a removal while `running` still are.
fn in_use(running: &[String]) -> Problem {
    Problem::new(
        IN_USE,
        format!("Still running: {}", running.join(", ")),
        "Their own files are among what this removes, and removing them from under a running \
         service can leave a part behind. Nothing was removed.",
        Remedy::new("Stop the stack first").with_detail("lemonfiber down"),
    )
    .or_try(
        Remedy::new("Have the services stopped and everything removed in one go")
            .with_detail("lemonfiber uninstall configuration"),
    )
    .in_state(State::Guided)
}

/// Where this machine keeps lemonfiber's files.
fn layout(ctx: &Ctx) -> Result<&Paths, Box<Problem>> {
    ctx.archives
        .as_ref()
        .map(|archiving| &archiving.paths)
        .ok_or_else(|| Box::new(nowhere()))
}

/// The refusal a run that cannot say where its own files go is answered with.
///
/// Not a guess at the usual place. A machine whose configuration home could not be
/// resolved is one whose files are somewhere this run cannot name, and answering
/// with the ordinary path would tell somebody to go and delete a directory that may
/// hold somebody else's things.
fn nowhere() -> Problem {
    Problem::new(
        NOWHERE_KNOWN,
        "this run cannot say where lemonfiber keeps its own files",
        "The configuration and data directories are resolved from this machine's own \
         conventions, and that did not work here — so there is nothing to list and nothing \
         safe to remove. Guessing at the usual place would risk naming a directory that is \
         somebody else's.",
        Remedy::new(
            "Run this as the account that installed lemonfiber, on a machine with a home \
             directory it can read",
        ),
    )
}
