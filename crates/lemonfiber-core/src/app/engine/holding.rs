//! Which services a start holds back because no fence or no egress can be written for
//! them, because a proof owed them did not hold, or until the operator gives what they
//! need to start, and what a start lemonfiber chose itself leaves out because of it.

use std::collections::BTreeSet;

use super::gate::Hold;
use super::{egressed, fenced, starts};
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::{Unran, Waiting};
use crate::project::Project;
use crate::stack::compose::Action;

/// Each service a start holds back because no fence, and each because no egress, can be
/// written for it, in words naming it and why; nothing for any other action.
///
/// # Errors
///
/// Where a start names one of them, as [`fenced::held_back`] and [`egressed::held_back`]
/// refuse it.
pub(super) fn held_back_by(
    action: &Action,
    project: &Project,
) -> Result<(Vec<String>, Vec<String>), Box<Problem>> {
    if !starts(action) {
        return Ok((Vec::new(), Vec::new()));
    }
    Ok((
        fenced::held_back(action, project)?,
        egressed::held_back(action, project)?,
    ))
}

/// Each service of `manifest`'s and every installed plugin's held back until the operator
/// gives what it needs to start, and each held back with one, with everything it waits
/// for, as status names them: what a start neither starts nor waits on.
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
    !Hold::of(project, service).is_empty()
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

/// Each of `services` the stack, as this machine would write it now from `manifest`, holds
/// back, with why, in the words a start naming it is refused with.
pub(crate) fn held_among(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    services: impl IntoIterator<Item = String>,
) -> Vec<Unran> {
    let project = written_now(ctx, manifest);
    services
        .into_iter()
        .filter_map(|service| {
            let because = Hold::said(&project, &service, || wanting(ctx, manifest))?;
            Some(Unran {
                service,
                because: because.into(),
            })
        })
        .collect()
}

/// The project as this machine would write it now from `manifest`.
fn written_now(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Project {
    let installed = crate::app::plugins::read(ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    crate::app::project::current(ctx, manifest, &installed)
}

/// Whether the stack, as this machine would write it now from `manifest`, holds a service
/// back for any reason: what a start lemonfiber makes of one service alone leaves out.
pub(crate) fn held_now(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> impl Fn(&str) -> bool + use<> {
    let project = written_now(ctx, manifest);
    move |service: &str| held(&project, service)
}

/// Every service the project written now from `manifest` declares.
pub(crate) fn declaring(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Vec<String> {
    crate::project::document::declared(&written_now(ctx, manifest).text)
}

/// `ran`, the services running before an update, with every service that belongs with them in
/// the project written now from `manifest`: each other service of a plugin one of them is of,
/// each the engine starts with any of these, and what lemonfiber writes beside any of them.
pub(crate) fn belonging(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    ran: &BTreeSet<String>,
) -> BTreeSet<String> {
    let register = crate::app::plugins::read_or_empty(ctx);
    let theirs = register
        .installed()
        .iter()
        .filter(|one| {
            one.services
                .iter()
                .any(|placed| ran.contains(&placed.service))
        })
        .flat_map(|one| &one.services)
        .map(|placed| placed.service.clone());
    let seeds: Vec<String> = ran.iter().cloned().chain(theirs).collect();
    with_beside(&written_now(ctx, manifest), &seeds)
}

/// `seeds` with each service of `project` the engine starts with one of them, the egress
/// written beside each of these, and the pass service where one of them asks it.
fn with_beside(project: &Project, seeds: &[String]) -> BTreeSet<String> {
    let mut kept = crate::project::document::started_with(&project.text, seeds);
    let started: Vec<String> = kept.iter().cloned().collect();
    kept.extend(project.egresses_of(&started));
    if !project
        .topology
        .beside(crate::pass::SERVICE)
        .is_disjoint(&kept)
    {
        kept.insert(crate::pass::SERVICE.to_owned());
    }
    kept
}

/// Each of `ran`, the services running before the stack was stopped, that a start brings back
/// by name: one the project written now from `manifest` declares and does not hold back.
pub(crate) fn returning(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    ran: impl IntoIterator<Item = String>,
) -> Vec<String> {
    let project = written_now(ctx, manifest);
    let declared = crate::project::document::declared(&project.text);
    ran.into_iter()
        .filter(|service| declared.contains(service) && !held(&project, service))
        .collect()
}

#[cfg(test)]
pub(super) mod tests;
