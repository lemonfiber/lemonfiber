//! What an update from 0.19.2 leaves the operator to put right at the proxy, and the arm
//! doing so as an operator does.
//!
//! The adapter 0.19.2 shipped wrote a configuration without the server Caddy answers its
//! metrics on, and the one this build ships reads such a file as edited by hand. This file
//! goes once the last release is 0.20.0.

use std::path::Path;

use lemonfiber_core::plugin::configuration;

use super::super::core::{Core, Ran};
use super::super::step;
use super::{at, documents, listed, stack_of};

/// The household's proxy.
const PROXY: &str = "caddy";

/// The table its adapter keeps in its configuration directory.
const TABLE: &str = "routing.json";

/// The step that hands the proxy its routes, as an act and a seed name it.
const ROUTES: &str = "The proxy's routes";

/// Hold `update` to having updated the stack and left the proxy's routes, and no other step,
/// to the operator: 0.19.2 wrote the proxy a configuration its adapter reads as edited by
/// hand, which [`refronted`] puts right.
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

/// Seed `core` once the proxy's table is deleted, as an operator does where the proxy refuses
/// a configuration written by another than its adapter, and hold the core to applying the
/// table again and to finding it in place at the seed after that.
///
/// # Panics
///
/// Where there is no table to delete, where a seed fails, where no table is written, or where
/// the routes are not applied once and then in place.
pub(super) fn refronted(core: &Core, root: &Path) {
    let table = configuration(&stack_of(root), PROXY).join(TABLE);
    let deleted = std::fs::remove_file(&table);
    assert!(deleted.is_ok(), "{}: {deleted:?}", table.display());
    println!("Deleted {}, as an operator would.", table.display());
    for routes in ["wired", "already-wired"] {
        let seeded = core.run(&["seed"], "");
        step(&seeded, "seed with the proxy's table gone");
        assert!(table.is_file(), "{} is not written again", table.display());
        let states: Vec<&str> = listed(&seeded, "/data/wirings")
            .filter(|one| at(one, "/connection") == ROUTES)
            .map(|one| at(one, "/state/state"))
            .collect();
        assert_eq!(states, [routes], "{}", seeded.printed);
    }
}
