//! What a service standing for a server the operator runs is said to be.

use lemonfiber_core::docker::OwnServer;

/// How `own` stands.
pub(super) fn stands(own: &OwnServer) -> String {
    let answers = if own.answers {
        "answers"
    } else {
        "does not answer"
    };
    format!("yours, {answers}")
}

/// Which server `own` is, after the service's name.
pub(super) fn named(own: &OwnServer) -> String {
    format!(" — your own media server {} at {}", own.name, own.address)
}
