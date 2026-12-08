//! What a start does with each service declaring egress no egress can be written for: holds
//! it back and says why, and refuses outright a start that names one.

use crate::error::codes::stack::SERVICE_UNEGRESSED;
use crate::error::{Problem, Remedy};
use crate::project::Project;
use crate::stack::compose::Action;

/// Each service declaring egress `project` holds back, in words naming it and why.
///
/// # Errors
///
/// Where `action` starts or restarts one of them by name: it would start unable to reach
/// what it needs, and starting nothing of what was asked for without saying so would be a
/// start that quietly did not happen.
pub(crate) fn held_back(action: &Action, project: &Project) -> Result<Vec<String>, Box<Problem>> {
    let named = match action {
        Action::Start(services) | Action::Restart(services) => services.as_slice(),
        _ => &[],
    };
    if let Some((service, why)) = project
        .unegressed
        .iter()
        .find(|(service, _)| named.contains(service))
    {
        return Err(Box::new(
            Problem::new(
                SERVICE_UNEGRESSED,
                format!(
                    "{service} declares egress, and no egress can be written for it, so it was \
                     not started"
                ),
                "It reaches outside the machine only through the egress lemonfiber writes \
                 beside it, which carries it to the hosts it names and to no other.",
                Remedy::new(
                    "Where this build's bundle pins no egress image, update lemonfiber to a \
                     release whose bundle pins one; where another service holds the egress's \
                     name, remove that service, then start again",
                ),
            )
            .with_detail(why.why(service)),
        ));
    }
    Ok(project
        .unegressed
        .iter()
        .map(|(service, why)| why.why(service))
        .collect())
}

#[cfg(test)]
mod tests;
