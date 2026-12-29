//! How the services lemonfiber does not hold are said.

use lemonfiber_core::model::{Ownerless, Unowned};

use super::unowned;

#[test]
fn nothing_is_said_where_every_service_is_held() {
    assert!(unowned(&[]).text().is_empty());
}

#[test]
fn a_closed_service_is_said_apart_from_one_the_household_reaches() {
    let said = unowned(&[
        Unowned::of("seerr", "Seerr", Ownerless::Nobodys),
        Unowned::of("ombi", "Ombi", Ownerless::Closed),
    ])
    .text();

    let (closed, reached) = said
        .split_once("Reached by the household, and not held by lemonfiber:")
        .unwrap_or_default();
    assert!(closed.contains("Not open to the household yet:"), "{said}");
    assert!(
        closed.contains("Ombi") && !closed.contains("Seerr"),
        "{said}"
    );
    assert!(closed.contains(": lemonfiber seed"), "{said}");
    assert!(
        reached.contains("Nobody owns Seerr yet. Whoever signs in first becomes its owner."),
        "{said}"
    );
    assert!(reached.contains("Sign in to it now"), "{said}");
}
