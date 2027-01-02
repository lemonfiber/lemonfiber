//! What an update from 0.19.2 leaves the operator to put right at the proxy.
//!
//! The adapter 0.19.2 shipped wrote a configuration without the server Caddy answers its
//! metrics on, and the one this build ships reads such a file as edited by hand. This file
//! goes once the last release is 0.20.0.

use std::path::Path;

use serde_json::Value;

use super::super::core::{Core, Ran};
use super::super::step;
use super::{at, documents, listed, stack_of};

/// The step that hands the proxy its routes, as an act and a seed name it.
const ROUTES: &str = "The proxy's routes";

/// The configuration 0.19.2 wrote, beneath the stack.
const WRITTEN: &str = "config/caddy/routing.json";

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

/// Do in the stack of `core` beneath `root` what that update says to, and hold it to leaving
/// nothing to put right: the configuration goes, and a seed writes it again.
///
/// # Panics
///
/// Where the configuration is not there to delete, the seed fails, or an update read still
/// leaves a step.
pub(super) fn routes_put_right(core: &Core, root: &Path) {
    let deleted = std::fs::remove_file(stack_of(root).join(WRITTEN));
    assert!(deleted.is_ok(), "{WRITTEN}: {deleted:?}");
    step(&core.run(&["seed"], ""), "the seed the update asked for");
    let read = core.run(&["update", "stack"], "");
    step(&read, "an update read after it");
    let left: Vec<&Value> = listed(&read, "/data/unsettled").collect();
    assert!(left.is_empty(), "still to put right: {left:?}");
}
