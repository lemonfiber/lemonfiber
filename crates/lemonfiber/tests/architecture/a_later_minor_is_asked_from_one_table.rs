//! What the core asks of a contract that came after its first minor stands in one table.
//!
//! A minor compared where it is needed is a need nothing lists, so a plugin is never told of
//! it. Only the table, and what it reads a filler's minor through, may ask for a minor.

use crate::source_tree::{production, sources, test_only};

/// Where the core lives.
const CORE: &str = "crates/lemonfiber-core/src/";

/// Each way a filler's declared minor is read.
const READ: [&str; 3] = [".declares(", "declared_minor(", "targets::declared("];

/// The files that may read one: the table, and what it reads one through.
const MAY: [&str; 3] = [
    "crates/lemonfiber-core/src/app/needing.rs",
    "crates/lemonfiber-core/src/app/targets/filled.rs",
    "crates/lemonfiber-core/src/wiring/fillers.rs",
];

/// What an entry of the table is made as, by name.
const ENTRY: &str = "needing::Needed";

/// How often `text` reads a filler's minor, or makes an entry of its own.
fn read(text: &str) -> usize {
    READ.iter()
        .chain(std::iter::once(&ENTRY))
        .map(|way| text.matches(way).count())
        .sum()
}

#[test]
fn a_fillers_minor_is_read_by_the_table_alone() {
    let mut through = 0;
    for (path, text) in sources() {
        let path = path.to_string_lossy().replace('\\', "/");
        if !path.starts_with(CORE) || test_only(std::path::Path::new(&path)) {
            continue;
        }
        let here = read(production(&text));
        if MAY.contains(&path.as_str()) {
            through += here;
        } else {
            assert_eq!(
                here, 0,
                "{path} reads the minor a filler declares: name what it needs in the table of \
                 app/needing.rs, and ask that entry"
            );
        }
    }
    assert!(through > 0, "the table reads no filler's minor");
}

#[test]
fn a_minor_read_beside_the_table_is_seen() {
    let beside =
        "filler\n    .declares(source::CAPABILITY, source::MAJOR)\n    .is_some_and(|m| m < 3)";
    assert_eq!(read(beside), 1);
    assert_eq!(read("use crate::app::needing::Needed;"), 1);
    assert_eq!(read("PASSWORDS.before_it(filler)"), 0);
}
