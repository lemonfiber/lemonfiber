//! What a start does with each fenced service no fence can be written for: holds it back
//! and says why, and refuses outright a start that names one.

use crate::error::codes::stack::SERVICE_UNFENCED;
use crate::error::{Problem, Remedy};
use crate::fence::asking::UNMAPPED;
use crate::fence::{Covered, Unfenced};
use crate::project::Project;
use crate::stack::compose::Action;

/// Each fenced service `project` holds back, in words naming it and why.
///
/// # Errors
///
/// Where `action` starts or restarts one of them by name: starting it unfenced is never
/// the fallback, and starting nothing of what was asked for without saying so would be
/// a start that quietly did not happen.
pub(crate) fn held_back(action: &Action, project: &Project) -> Result<Vec<String>, Box<Problem>> {
    let named = match action {
        Action::Start(services) | Action::Restart(services) => services.as_slice(),
        _ => &[],
    };
    if let Some((service, why)) = project
        .unfenced
        .iter()
        .find(|(service, _)| named.contains(service))
    {
        return Err(refused(service, why));
    }
    Ok(project
        .unfenced
        .iter()
        .map(|(service, why)| why.why(service))
        .collect())
}

/// The refusal of a start or a restart naming `service`, held back because no fence can be
/// written for it.
pub(super) fn refused(service: &str, why: &Unfenced) -> Box<Problem> {
    if let Unfenced::Covered(covered) = why {
        return Box::new(covering(service, covered));
    }
    let refused = Problem::new(
        SERVICE_UNFENCED,
        format!(
            "{service} runs only in a closed network, and it could not be held to one, so it \
             was not started"
        ),
        "Its network is one a fence lemonfiber writes beside it closes to the host's own \
         addresses and every private address its rules do not pass, or one its guard closes \
         to everything but the tunnel; its program is held back until that has happened.",
        Remedy::new(
            "Check the container engine is running and can fetch the fence's image and the \
             service's own, then start again",
        ),
    )
    .with_detail(why.why(service));
    Box::new(if *why == Unfenced::Unaddressed {
        refused.or_try(Remedy::new(UNMAPPED))
    } else {
        refused
    })
}

/// The refusal of a start or a restart naming `service`, whose image leads a mount over the
/// program that holds it back, as `covered` says.
fn covering(service: &str, covered: &Covered) -> Problem {
    Problem::new(
        SERVICE_UNFENCED,
        covered.summary(service),
        covered.meaning(service),
        Remedy::new(covered.remedy()),
    )
    .with_detail(format!(
        "{service}'s image leads {} to {}, over the program that holds it back until its network \
         is closed",
        covered.path, covered.to
    ))
}

#[cfg(test)]
mod tests;
