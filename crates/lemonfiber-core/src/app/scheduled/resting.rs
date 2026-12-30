//! Keeping every run-and-exit service from running while an operation copies or replaces the
//! files of the stack.
//!
//! A run is no part of what a stop stops, so one that is going goes on writing what the
//! operation is about to read. The operation waits for it before it stops anything, by taking
//! the lock each run holds while it goes, and keeps the locks until the stack is back: a run
//! that falls due meanwhile finds its lock held and is looked at again the minute after.
//!
//! The stack's own claim is held first and a run never waits for it, so neither waits on the
//! other. A lock belongs to the process that holds it: the machine gives it back when that
//! process ends, however it ends.

use std::fs::File;
use std::path::PathBuf;
use std::time::Duration;

use super::records;
use crate::app::engine::Claim;
use crate::app::Ctx;
use crate::error::codes::life::RUN_STILL_GOING;
use crate::error::{Diagnose, Problem, Remedy, State};
use crate::model::StillGoing;
use crate::ports::docker::{Container, Lifecycle};
use crate::scheduled::kept;
use crate::stack::compose::Action;

/// How often a run that is going is looked at again.
const AGAIN: Duration = Duration::from_secs(1);

/// How long an operation waits for the runs that are going, holding the stack: well under
/// what the next operation waits for the stack itself.
const PATIENCE: Duration = Duration::from_secs(120);

/// Every run-and-exit service an operation reaches, kept from running until this is dropped.
#[derive(Debug, Default)]
pub(crate) struct Rested {
    locks: Vec<(String, File)>,
    notes: Vec<PathBuf>,
}

impl Rested {
    /// Whether the lock of `service` is held.
    fn holds(&self, service: &str) -> bool {
        self.locks.iter().any(|(held, _)| held == service)
    }
}

impl Drop for Rested {
    fn drop(&mut self) {
        for note in &self.notes {
            let _ = lemonfiber_platform::fs::remove_file(note);
        }
    }
}

/// Keep each run-and-exit service from running, or each of `among` where services are named,
/// for the operation `doing` that holds the stack and is about to copy or replace their files:
/// once every run that is going has ended. A stack that is stopped already is no exception,
/// since a run that found it running may start its container a moment after. Nothing is held for
/// a rehearsal.
///
/// Before the stack is stopped, and before it is asked whether it stands still. An operation
/// that holds this carries out no other that takes it: that one would wait for its own.
///
/// # Errors
///
/// Where a run is still going once this has waited as long as it does, or a lock cannot be
/// opened. Nothing was stopped, and no lock is held. A record of what is installed that cannot
/// be read is no error: no run starts without it either.
pub(crate) async fn rested(
    ctx: &Ctx,
    _claim: &Claim,
    doing: &str,
    among: Option<&[String]>,
) -> Result<Rested, Box<Problem>> {
    let mut rested = Rested::default();
    let Some(directory) = records(ctx).filter(|_| !ctx.dry_run) else {
        return Ok(rested);
    };
    let reached = |service: &String| among.is_none_or(|among| among.contains(service));
    let register = crate::app::plugins::read_or_empty(ctx);
    let services: Vec<String> = crate::scheduled::of(ctx, register.installed())
        .into_iter()
        .map(|one| one.service)
        .filter(reached)
        .collect();
    let mut waited = Duration::ZERO;
    loop {
        let mut going = Vec::new();
        for service in &services {
            if rested.holds(service) {
                continue;
            }
            let locked = kept::locked(&directory, service).map_err(|why| {
                Box::new(
                    crate::config::store::Failure::NotWritten {
                        path: kept::locks(&directory),
                        reason: why.to_string(),
                    }
                    .problem(),
                )
            })?;
            match locked {
                Some(lock) => {
                    rested.notes.push(kept::noted(&directory, service, doing));
                    rested.locks.push((service.clone(), lock));
                }
                None => going.push(service.clone()),
            }
        }
        let containers: Vec<Container> = still(ctx)
            .await
            .into_iter()
            .filter(|one| reached(&one.service))
            .collect();
        going.extend(containers.iter().map(|one| one.service.clone()));
        going.sort();
        going.dedup();
        if going.is_empty() {
            return Ok(rested);
        }
        if waited >= PATIENCE {
            return Err(Box::new(unended(doing, &going, &containers)));
        }
        if waited.is_zero() {
            ctx.narrator.say(&waiting(doing, &going)).await;
        }
        tokio::time::sleep(AGAIN).await;
        waited = waited.saturating_add(AGAIN);
    }
}

/// Each run that went on after `action` stopped what it reaches of `forms`: every one where it
/// was to stop the whole stack, and otherwise each of a service `addressed`. None after an
/// action that stops nothing.
pub(crate) async fn still_going(
    ctx: &Ctx,
    forms: &[String],
    action: &Action,
    addressed: &[String],
) -> Vec<StillGoing> {
    let whole = match action {
        Action::Down => forms.is_empty(),
        Action::Stop(named) => forms.is_empty() && named.is_empty(),
        _ => return Vec::new(),
    };
    still(ctx)
        .await
        .into_iter()
        .filter(|run| whole || addressed.contains(&run.service))
        .map(|run| StillGoing {
            service: run.service,
            stop: format!("docker stop {}", crate::shell::word(&run.id)),
        })
        .collect()
}

/// Each container that runs one command of its service once and is still going, which no stop
/// of the stack reaches; none where the engine cannot say.
async fn still(ctx: &Ctx) -> Vec<Container> {
    let listed = ctx.seams.engine.list(&ctx.settings.project).await;
    listed
        .unwrap_or_default()
        .into_iter()
        .filter(|one| one.one_off && live(one))
        .collect()
}

/// Whether `container` may still be writing.
fn live(container: &Container) -> bool {
    matches!(
        container.lifecycle,
        Lifecycle::Running | Lifecycle::Paused | Lifecycle::Restarting
    )
}

/// What is said while `doing` waits for the runs of `going` to end.
fn waiting(doing: &str, going: &[String]) -> String {
    format!(
        "waiting for a run of {} to end before going on with: {doing}",
        going.join(", ")
    )
}

/// The refusal of `doing` for the runs of `going` that did not end in time, the engine
/// holding `containers` of them.
fn unended(doing: &str, going: &[String], containers: &[Container]) -> Problem {
    let refused = Problem::new(
        RUN_STILL_GOING,
        format!("A run of {} is still going", going.join(", ")),
        format!(
            "It may be writing files this would copy or replace, and a stop of the stack does \
             not stop it. This waited {} seconds for it to end and then stopped nothing and \
             changed nothing: {doing}.",
            PATIENCE.as_secs()
        ),
        Remedy::new("Try again once the run has ended; the stack's status says whether it has")
            .with_detail("lemonfiber status"),
    )
    .in_state(State::Guided);
    let ids: Vec<&str> = containers.iter().map(|one| one.id.as_str()).collect();
    if ids.is_empty() {
        return refused;
    }
    let stop: Vec<&str> = ["docker", "stop"].into_iter().chain(ids).collect();
    refused.or_try(
        Remedy::new("If it never ends, stop its container yourself")
            .with_detail(crate::shell::here(&stop)),
    )
}
