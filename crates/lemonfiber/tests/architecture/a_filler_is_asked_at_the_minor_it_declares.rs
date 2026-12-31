//! A filler is asked only what the minor it declares reaches.
//!
//! The client every contract is asked through refuses to send a field added after the minor
//! it was told the filler declares, and reads one told nothing as declaring none. So every
//! place the core makes one says what the filler's manifest declares, and that client is the
//! one thing that writes a request to a filler.

use crate::source_tree::{production, sources, test_only};

/// Where the core lives.
const CORE: &str = "crates/lemonfiber-core/src/";

/// A client of a filler's contracts, made.
const MADE: &str = "Contracted::new(";

/// The client told what the filler declares.
const TOLD: &str = ".declaring(";

/// The files of the core, each as the text it ships, by its path written with `/`.
fn core() -> impl Iterator<Item = (String, String)> {
    sources()
        .into_iter()
        .filter(|(path, _)| !test_only(path))
        .map(|(path, text)| {
            (
                path.to_string_lossy().replace('\\', "/"),
                production(&text).to_owned(),
            )
        })
        .filter(|(path, _)| path.starts_with(CORE))
}

/// How many clients `text` makes, and how many of them are not told at once what is declared.
fn untold(text: &str) -> (usize, usize) {
    let made: Vec<&str> = text.split(MADE).skip(1).collect();
    let untold = made
        .iter()
        .filter(|rest| !after_the_call(rest).trim_start().starts_with(TOLD))
        .count();
    (made.len(), untold)
}

/// What follows the call whose arguments `rest` opens with.
fn after_the_call(rest: &str) -> &str {
    let mut open = 1_usize;
    for (at, character) in rest.char_indices() {
        match character {
            '(' => open += 1,
            ')' => open -= 1,
            _ => {}
        }
        if open == 0 {
            return rest.get(at + 1..).unwrap_or_default();
        }
    }
    ""
}

#[test]
fn every_client_the_core_makes_is_told_what_its_filler_declares() {
    let mut made = 0;
    for (path, text) in core() {
        let (here, untold) = untold(&text);
        assert_eq!(
            untold, 0,
            "{path} asks a filler over its contracts without saying the minors it declares"
        );
        made += here;
    }
    assert!(
        made > 0,
        "nothing in the core asks a filler over its contracts"
    );
}

#[test]
fn a_client_told_nothing_is_seen() {
    let told = "Contracted::new(a(), format!(\"{b}\"))\n    .declaring(&c)";
    assert_eq!(untold(told), (1, 0));
    assert_eq!(untold("Contracted::new(a); b.declaring(&c)"), (1, 1));
    assert_eq!(untold("Contracted::new("), (1, 1));
}
