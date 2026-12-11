//! Which services a start holds back because no fence or no egress can be written for
//! them, and what a start lemonfiber chose itself leaves out because of it.

use super::{egressed, fenced, starts};
use crate::error::Problem;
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

/// `action` with each service `project` holds back left out of the services a start names,
/// or `action` itself where it names nothing else, since a start naming none is the whole plan.
pub(super) fn leaving_held(action: &Action, project: &Project) -> Action {
    let held = |service: &String| {
        project.unfenced.iter().any(|(one, _)| one == service)
            || project.unegressed.iter().any(|(one, _)| one == service)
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
