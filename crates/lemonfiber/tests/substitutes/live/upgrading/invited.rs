//! Somebody 0.19.2 invited, and the record it wrote of that, carried into this build: they are
//! named as somebody whose account opens without a password, and inviting goes on over the record.
//!
//! This file goes once the last release is 0.20.0.

use super::super::core::{Core, Ran};
use super::super::invited::{chosen, link};
use super::super::step;
use super::{at, listed};

/// Whoever the release invites.
const EARLIER: &str = "asked-before";

/// Whoever this build invites.
const NEW: &str = "asked-after";

/// Have the `released` lemonfiber invite somebody, who never answers.
///
/// # Panics
///
/// Where it does not, or writes the offer down in the shape of this build.
pub(super) fn before(released: &Core) {
    step(
        &released.run(&["invite", EARLIER], ""),
        "the release's invite",
    );
    let record = std::fs::read_to_string(released.paths().invitations())
        .ok()
        .and_then(|held| serde_json::from_str::<serde_json::Value>(&held).ok())
        .unwrap_or_default();
    let offers = record.as_object().map_or(0, serde_json::Map::len);
    assert!(
        offers == 1 && record.get("format").is_none(),
        "the release keeps its offers in another shape"
    );
}

/// Have `core` invite somebody over that record, who chooses a password by their link, with
/// whoever the release invited named before and after.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it.
pub(super) fn after(core: &Core) {
    still_open(&core.run(&["household"], ""));
    let invited = core.run(&["invite", NEW], "");
    step(&invited, "an invitation over the release's record");
    let _ = chosen(&link(&invited), NEW);
    let household = core.run(&["household"], "");
    still_open(&household);
    assert_eq!(
        stands(&household, NEW),
        Some(("active", "password")),
        "{}",
        household.printed
    );
}

/// Hold `household` to naming whoever the release invited as invited, in an account that opens
/// without a password.
fn still_open(household: &Ran) {
    step(household, "the household");
    assert_eq!(
        stands(household, EARLIER),
        Some(("invited", "open")),
        "{}",
        household.printed
    );
}

/// How `member` stands in `household`, and how they get in.
fn stands<'a>(household: &'a Ran, member: &str) -> Option<(&'a str, &'a str)> {
    listed(household, "/data/members")
        .find(|one| at(one, "/name") == member)
        .map(|one| (at(one, "/standing"), at(one, "/way_in")))
}
