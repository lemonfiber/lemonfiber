//! What to do about a credential its live test fell short on, and the refusal of one
//! given to be kept that the test did not prove.

use crate::error::codes::cred::{GIVEN_REJECTED, GIVEN_UNANSWERED};
use crate::error::{Code, Problem, Remedy, State};

use super::{Credential, Validation};

/// The codes a credential given to be kept is refused under.
pub const REFUSALS: [Code; 2] = [GIVEN_REJECTED, GIVEN_UNANSWERED];

/// The service `credential` is for, and what of it the operator gives.
const fn named(credential: &Credential) -> (&'static str, &'static str) {
    match credential {
        Credential::Indexer { .. } => ("indexer", "API key"),
        Credential::Usenet { .. } => ("Usenet provider", "login"),
    }
}

/// What to do about `credential` where its service refused it.
#[must_use]
pub fn correcting(credential: &Credential) -> Remedy {
    let (service, secret) = named(credential);
    Remedy::new(format!(
        "Correct the {service}'s {secret}, then try it again"
    ))
}

/// What to do about `credential` where nothing answered for its service.
#[must_use]
pub fn reaching(credential: &Credential) -> Remedy {
    if matches!(credential, Credential::Usenet { secure: false, .. }) {
        return Remedy::new("Reach the Usenet provider over TLS, usually port 563, then try again");
    }
    let (service, _) = named(credential);
    Remedy::new(format!(
        "Check the {service} is reachable, then try again once it answers"
    ))
}

/// What to do about a credential its service accepted and is limiting.
#[must_use]
pub fn waiting() -> Remedy {
    Remedy::new("Leave it a while and check again")
}

/// The refusal of `credential`, given to be kept, where proving it came to `outcome`:
/// nothing where the service accepted it.
#[must_use]
pub fn refused(credential: &Credential, outcome: &Validation) -> Option<Problem> {
    let (service, secret) = named(credential);
    let (code, summary, meaning, detail, remedy) = match outcome {
        Validation::Valid { .. } | Validation::Degraded { .. } => return None,
        Validation::Rejected { detail } => (
            GIVEN_REJECTED,
            format!("The {service} refused the {secret} given"),
            format!(
                "The {service} answered and refused the {secret}, so it was not kept. Whatever \
                 was in force before is still in force."
            ),
            detail,
            correcting(credential),
        ),
        Validation::Unreachable { detail } => (
            GIVEN_UNANSWERED,
            format!("The {service} did not answer, so the {secret} given was not kept"),
            format!(
                "Nothing answered for the {service}, so the {secret} could not be proven and was \
                 not kept. Whatever was in force before is still in force."
            ),
            detail,
            reaching(credential),
        ),
    };
    Some(
        Problem::new(code, summary, meaning, remedy)
            .in_state(State::Guided)
            .with_detail(detail.clone()),
    )
}

#[cfg(test)]
mod tests;
