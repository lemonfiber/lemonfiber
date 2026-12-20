//! Which services a start holds back because no fence or no egress can be written for
//! them, or because they wait, and what a start lemonfiber chose itself leaves out because
//! of it.

use super::{egressed, fenced, starts};
use crate::error::codes::stack::SERVICE_WAITING;
use crate::error::{Problem, Remedy};
use crate::project::Project;
use crate::stack::compose::Action;

/// Each service a start holds back because no fence, and each because no egress, can be
/// written for it, in words naming it and why; nothing for any other action.
///
/// # Errors
///
/// Where a start names one of them, as [`fenced::held_back`] and [`egressed::held_back`]
/// refuse it, or a start or a restart names one waiting, as [`waiting`] refuses it.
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

/// Nothing where `action` names no service `project` holds back waiting.
///
/// # Errors
///
/// Where a start or a restart names one: the engine starts a service a command names
/// whatever profile it is written under, so a start naming it would start it before it is
/// given what it needs or before a proof owed it holds.
pub(super) fn waiting(action: &Action, project: &Project) -> Result<(), Box<Problem>> {
    let named = match action {
        Action::Start(services) | Action::Restart(services) => services.as_slice(),
        _ => &[],
    };
    match named
        .iter()
        .find(|service| project.waiting.contains(service))
    {
        Some(service) => Err(Box::new(Problem::new(
            SERVICE_WAITING,
            format!(
                "{service} is held back until it is given what it needs and every proof \
                 owed it holds, so it was not started"
            ),
            "It waits for a value only the operator gives, or a proof its plugin owes was \
             asked of it and did not hold.",
            Remedy::new(
                "Give it what it waits for with lemonfiber settings secret, or change what it \
                 reads with lemonfiber settings set: either starts it and asks every proof owed \
                 it again",
            ),
        ))),
        None => Ok(()),
    }
}

/// `action` with each service `project` holds back left out of the services a start names,
/// or `action` itself where it names nothing else, since a start naming none is the whole plan.
pub(super) fn leaving_held(action: &Action, project: &Project) -> Action {
    let held = |service: &String| {
        project.unfenced.iter().any(|(one, _)| one == service)
            || project.unegressed.iter().any(|(one, _)| one == service)
            || project.waiting.contains(service)
    };
    match action {
        Action::Start(services) => {
            let kept: Vec<String> = services.iter().filter(|one| !held(one)).cloned().collect();
            if kept.is_empty() {
                action.clone()
            } else {
                Action::Start(kept)
            }
        }
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests;
