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

use std::collections::BTreeMap;
use std::path::Path;

use crate::config::paths::Paths;
use crate::error::{Code, Problem, Remedy, State};
use crate::ports::docker::Lifecycle;
use crate::project::entry::{CONFIGURATION_TREE, MOUNT_TREE};
use crate::stored::{last_of_it, stored, Left, Removal, Service, Stored};
use crate::uninstall::Backups;

use crate::app::{engine, Ctx};
use crate::error::codes::kept::{IN_USE, NOWHERE_KNOWN};

/// The refusals of a removal that a client branches on.
pub const REFUSALS: [Code; 1] = [IN_USE];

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
    let listed = Stored {
        services: services(paths),
        running: running(ctx).await,
        ..stored(paths, removal)
    };
    match crate::uninstall::run::backups(ctx).filter(|left| left.alone) {
        Some(left) => only(left, listed),
        None => listed,
    }
}

/// What is `listed`, but for everything that is not there any more: the backups are all
/// that is `left`.
fn only(left: Backups, listed: Stored) -> Stored {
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
        only_backups: Some(left),
        ..listed
    }
}

/// Each service with files of its own beneath the stack this build carries, by name.
fn services(paths: &Paths) -> Vec<Service> {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for tree in [CONFIGURATION_TREE, MOUNT_TREE] {
        for entry in std::fs::read_dir(paths.stack().join(tree))
            .into_iter()
            .flatten()
            .flatten()
        {
            found
                .entry(entry.file_name().to_string_lossy().into_owned())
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
async fn running(ctx: &Ctx) -> Option<Vec<String>> {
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

/// Remove everything lemonfiber keeps on this machine, or say what that would be.
///
/// # Errors
///
/// Returns a [`Problem`] where this run could not resolve where its own files go, where
/// another run holds the stack for longer than this one waits, where a service still runs, and
/// where a run of one on its schedule does not end in time. An engine that does not answer is no reason: this is how somebody whose engine is
/// gone takes lemonfiber off the machine.
pub(crate) async fn forget(ctx: &Ctx, confirm: bool) -> Result<Stored, Box<Problem>> {
    let paths = layout(ctx)?.clone();
    if !confirm || ctx.dry_run {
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
    let roots = [paths.config_dir(), paths.data_dir()].map(Path::to_path_buf);
    drop(rested);
    let erased = engine::erased(ctx, &claim, roots.into(), None).await;
    engine::released(claim).await;
    let mut gone = Vec::new();
    let mut left = Vec::new();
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
        ..before
    })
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
