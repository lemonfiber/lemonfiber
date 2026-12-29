//! What an update from 0.19.2 leaves the operator to put right at the proxy.
//!
//! The adapter 0.19.2 shipped wrote a configuration without the server Caddy answers its
//! metrics on, and the one this build ships reads such a file as edited by hand. This file
//! goes once the last release is 0.20.0.

use super::super::core::Ran;
use super::{at, documents, listed};

/// The step that hands the proxy its routes, as an act and a seed name it.
const ROUTES: &str = "The proxy's routes";

/// Hold `update` to having updated the stack and left the proxy's routes, and no other step,
/// to the operator: 0.19.2 wrote the proxy a configuration its adapter reads as edited by
/// hand.
///
/// # Panics
///
/// Where it did not update, leaves another step or none, or ends as a success over one.
pub(super) fn routes_left(update: &Ran) {
    let states: Vec<&str> = documents(update)
        .map(|said| at(said, "/data/state"))
        .filter(|state| !state.is_empty())
        .collect();
    let left: Vec<&str> = listed(update, "/data/unsettled")
        .map(|one| at(one, "/step"))
        .collect();
    assert_eq!(states, ["updated"], "{}", update.printed);
    assert_eq!(left, [ROUTES], "what it left:\n{}", update.printed);
    assert!(!update.succeeded, "a success over what it left");
}
