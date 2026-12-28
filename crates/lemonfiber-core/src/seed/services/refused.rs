//! What a sign-in the request service does not take leaves the household's identity in.

use super::{unreached, State};
use crate::ports::service::{Failure, IdentitySource};

/// What a refused sign-in through `source` leaves the identity in: waiting, where `source`
/// carries no credential and its owner signs in themself, and unreached otherwise.
pub(super) fn unestablished(failure: &Failure, source: &IdentitySource) -> State {
    match failure {
        Failure::Refused { detail, .. } if source.credential.is_none() => State::Skipped {
            reason: detail.clone(),
        },
        _ => unsigned(failure, source),
    }
}

/// What `failure` leaves the identity in: failed, naming both and what to do, where the
/// request service cannot sign a household in through `source`, and unreached otherwise.
pub(super) fn unsigned(failure: &Failure, source: &IdentitySource) -> State {
    match failure {
        Failure::Unsupported { service, detail } => State::Failed {
            detail: format!(
                "{service} cannot sign the household in through {}: {detail}. Nobody can ask \
                 for anything until another request service or another media server is chosen, \
                 with lemonfiber wiring fill",
                source.protocol.0
            ),
        },
        _ => unreached(failure),
    }
}
