//! Which services a start holds back because no fence or no egress can be written for
//! them, because a proof owed them did not hold, or until the operator gives what they
//! need to start, and what a start lemonfiber chose itself leaves out because of it.

use super::{egressed, fenced, starts};
use crate::app::Ctx;
use crate::error::codes::stack::{SERVICE_OWED, SERVICE_WAITING};
use crate::error::{Problem, Remedy};
use crate::model::Waiting;
use crate::project::Project;
use crate::stack::compose::Action;

/// Each service a start holds back because no fence, and each because no egress, can be
/// written for it, in words naming it and why; nothing for any other action.
///
/// # Errors
///
/// Where a start names one of them, as [`fenced::held_back`] and [`egressed::held_back`]
/// refuse it, or a start or a restart names one a proof is owed, as [`waiting`] refuses it.
pub(super) fn held_back_by(
    action: &Action,
    project: &Project,
) -> Result<(Vec<String>, Vec<String>), Box<Problem>> {
    waiting(action, project)?;
    if !starts(action) {
        return Ok((Vec::new(), Vec::new()));
    }
    Ok((
        fenced::held_back(action, project)?,
        egressed::held_back(action, project)?,
    ))
}

/// Nothing where `action`, as every path to the engine composes it, starts or restarts by
/// name no service `project` holds back until the operator gives what it needs, nor starts
/// by name one no fence or no egress can be written for: the one gate every start passes,
/// whoever chose it.
///
/// # Errors
///
/// Where it names one, as [`valued`], [`fenced::held_back`] and [`egressed::held_back`]
/// refuse it, `wanting` saying what each held back waits for.
pub(super) fn gated(
    action: &Action,
    project: &Project,
    wanting: impl FnOnce() -> Vec<Waiting>,
) -> Result<(), Box<Problem>> {
    valued(action, project, wanting)?;
    if starts(action) {
        fenced::held_back(action, project)?;
        egressed::held_back(action, project)?;
    }
    Ok(())
}

/// Nothing where `action` names no service `project` holds back until the operator gives
/// what it needs to start, each with what it waits for as `wanting` names it.
///
/// # Errors
///
/// Where a start or a restart names one: the engine starts a service a command names
/// whatever profile it is written under, so a start naming it would start it without them
/// (`ARCH-R351`).
pub(super) fn valued(
    action: &Action,
    project: &Project,
    wanting: impl FnOnce() -> Vec<Waiting>,
) -> Result<(), Box<Problem>> {
    let named = match action {
        Action::Start(services) | Action::Restart(services) => services.as_slice(),
        _ => &[],
    };
    let Some(service) = named
        .iter()
        .find(|service| project.waiting.contains(service) && !project.owing.contains(service))
    else {
        return Ok(());
    };
    let said = wanting()
        .iter()
        .find(|one| &one.service == service)
        .map_or_else(
            || format!("{service} waits for what only the operator gives"),
            Waiting::said,
        );
    Err(Box::new(
        Problem::new(
            SERVICE_WAITING,
            format!(
                "{service} is held back until the operator gives what it needs, so it was not \
                 started"
            ),
            "It waits for a setting or a secret only the operator gives, or runs through or \
             beside a service that does.",
            Remedy::new(
                "Give it what it waits for with lemonfiber settings set or lemonfiber settings \
                 secret: that starts it where a form holding it runs",
            ),
        )
        .with_detail(said),
    ))
}

/// Nothing where `action` names no service `project` holds back until a proof owed it holds.
///
/// # Errors
///
/// Where a start or a restart names one: the engine starts a service a command names
/// whatever profile it is written under, so a start naming it would start it before a proof
/// owed it holds.
pub(super) fn waiting(action: &Action, project: &Project) -> Result<(), Box<Problem>> {
    let named = match action {
        Action::Start(services) | Action::Restart(services) => services.as_slice(),
        _ => &[],
    };
    match named.iter().find(|service| project.owing.contains(service)) {
        Some(service) => Err(Box::new(Problem::new(
            SERVICE_OWED,
            format!(
                "{service} is held back until every proof owed it holds, so it was not started"
            ),
            "A proof its plugin owes was asked of it and did not hold.",
            Remedy::new(
                "Give it what it waits for with lemonfiber settings secret, or change what it \
                 reads with lemonfiber settings set: either starts it and asks every proof owed \
                 it again",
            ),
        ))),
        None => Ok(()),
    }
}

/// Each service of `manifest`'s and every installed plugin's held back until the operator
/// gives what it needs to start, and each held back with one, with everything it waits
/// for, as status names them: what a start neither starts nor waits on (`B2-R25`).
pub(crate) fn wanting(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Vec<Waiting> {
    let installed = crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    crate::settings::run::waiting(ctx, manifest, &installed)
}

/// Whether `project` holds `service` back: no fence or no egress can be written for it, or
/// it waits under [`crate::project::WAITING`] for a value, for a proof owed it, or with one
/// that does.
pub(super) fn held(project: &Project, service: &str) -> bool {
    project.unfenced.iter().any(|(one, _)| one == service)
        || project.unegressed.iter().any(|(one, _)| one == service)
        || project.owing.iter().any(|one| one == service)
        || project.waiting.iter().any(|one| one == service)
}

/// `action` with each service `project` holds back left out of the services a start names,
/// or `action` itself where it names nothing else, since a start naming none is the whole plan.
pub(super) fn leaving_held(action: &Action, project: &Project) -> Action {
    match action {
        Action::Start(services) => {
            let kept: Vec<String> = services
                .iter()
                .filter(|one| !held(project, one))
                .cloned()
                .collect();
            if kept.is_empty() {
                action.clone()
            } else {
                Action::Start(kept)
            }
        }
        other => other.clone(),
    }
}

/// The moves on offer and the services held back, each with what it waits for, where
/// `action` starts the stack `manifest` declares; neither otherwise.
pub(super) async fn moved_and_waiting(
    ctx: &Ctx,
    action: &crate::stack::compose::Action,
    manifest: &lemonfiber_manifest::Manifest,
) -> (
    Vec<crate::app::plugins::moving_in::MoveOffered>,
    Vec<crate::model::Waiting>,
) {
    if super::starts(action) {
        (
            crate::app::plugins::moving_in::on_offer(ctx, manifest).await,
            wanting(ctx, manifest),
        )
    } else {
        (Vec::new(), Vec::new())
    }
}

#[cfg(test)]
mod tests;
