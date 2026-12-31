//! Whether a filler offers an operation is read from what its plugin states.
//!
//! The minor a filler declares says which operations and fields its adapter knows, and never
//! that it offers one. So one place reads a minor, answering whether a field is taken and
//! whether an operation is offered, and nothing else in the core compares one.

use crate::source_tree::{production, sources, test_only};

/// Where the core lives.
const CORE: &str = "crates/lemonfiber-core/src/";

/// The one file that reads the minor a filler declares.
const READS: &str = "crates/lemonfiber-core/src/wiring/fillers/offering.rs";

/// Each way to read the minor a filler declares.
const MINORS: [&str; 2] = [".declares(", "declared_minor("];

/// Whether `text` reads the minor a filler declares.
fn reads_a_minor(text: &str) -> bool {
    MINORS.iter().any(|read| text.contains(read))
}

#[test]
fn only_a_filler_itself_reads_the_minor_it_declares() {
    let mut read = false;
    for (path, text) in sources().into_iter().filter(|(path, _)| !test_only(path)) {
        let path = path.to_string_lossy().replace('\\', "/");
        if !path.starts_with(CORE) || !reads_a_minor(production(&text)) {
            continue;
        }
        assert_eq!(
            path, READS,
            "reads a minor to decide what a filler does: ask whether it offers the operation or \
             takes the field"
        );
        read = true;
    }
    assert!(read, "nothing reads the minor a filler declares");
}

#[test]
fn a_minor_that_is_read_is_seen() {
    assert!(reads_a_minor("filler.declares(CAPABILITY, MAJOR)"));
    assert!(reads_a_minor(
        "lemonfiber_contract::declared_minor(a, b, 1)"
    ));
    assert!(!reads_a_minor(
        "filler.offers(&OPERATION) && filler.takes(&FIELD)"
    ));
}
