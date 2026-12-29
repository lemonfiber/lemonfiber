use lemonfiber_fixtures::scratch::Scratch;

use super::Copy;

/// A configuration directory nothing can be made beside refuses the copy and leaves it without one.
#[test]
fn a_configuration_nothing_can_be_staged_in_is_refused() {
    let scratch = Scratch::new("copy-in-the-way");
    let config = scratch.path().join("lemonfiber");
    assert!(std::fs::write(&config, "a file").is_ok());
    let mut copy = Copy::default();

    assert!(copy.configuration(&config, 7).is_err());

    assert!(copy.places().is_empty());
}
