//! Whether the stack has updates is asked only by a command somebody gave.

use std::path::Path;

use crate::source_tree::{production, sources, test_only};

/// The files that turn an operator's own command into the stack's update, and those
/// that carry a command already given to it: the dispatch, a rehearsal's reading of it,
/// and the rehearsal that withholds its confirmation.
const ASKING: &[&str] = &[
    "crates/lemonfiber-core/src/app.rs",
    "crates/lemonfiber-core/src/app/rehearsal.rs",
    "crates/lemonfiber-core/src/app/rehearsal/withheld.rs",
    "crates/lemonfiber/src/main.rs",
    "crates/lemonfiber/src/translate.rs",
    "crates/lemonfiber/src/updating.rs",
    "crates/lemonfiber-api/src/actions/named.rs",
    "crates/lemonfiber-api/src/entitled.rs",
    "crates/lemonfiber-api/src/read/table/naming.rs",
];

/// The module that works out what is available.
const WORKING_OUT: &str = "crates/lemonfiber-core/src/update";

/// Every shipped file whose code holds `needle`.
fn holding(needle: &str) -> Vec<String> {
    sources()
        .iter()
        .filter(|(path, _)| !test_only(path))
        .filter(|(_, text)| production(text).contains(needle))
        .map(|(path, _)| path.display().to_string())
        .collect()
}

#[test]
fn the_stacks_update_is_reached_only_from_a_command_somebody_gave() {
    let reaching: Vec<String> = holding("Command::Update(")
        .into_iter()
        .filter(|path| !ASKING.contains(&path.as_str()))
        .collect();

    assert!(
        reaching.is_empty(),
        "an operator who stays on the versions in force is never asked again, so only \
         a command they gave reaches the stack's update: {reaching:?}"
    );
}

#[test]
fn what_is_available_is_worked_out_only_by_the_update() {
    let working: Vec<String> = holding("update::changes(")
        .into_iter()
        .filter(|path| !Path::new(path).starts_with(WORKING_OUT))
        .collect();

    assert!(
        working.is_empty(),
        "what the stack could move to is worked out by the update alone: {working:?}"
    );
}

#[test]
fn the_files_that_may_ask_are_there_to_ask() {
    let gone: Vec<&str> = ASKING
        .iter()
        .copied()
        .filter(|path| {
            !sources()
                .get(Path::new(path))
                .is_some_and(|text| production(text).contains("Command::Update("))
        })
        .collect();

    assert!(
        gone.is_empty(),
        "an allowance names a file that no longer asks: {gone:?}"
    );
}
