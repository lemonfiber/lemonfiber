//! Every answer is described by what it is sent with, in the one place that does so.

use crate::source_tree::{production, sources, test_only};

/// What draws the shape of a type as it is read.
const AS_READ: &str = "schema_for!(";

/// The envelope every answer arrives in.
const ENVELOPE: &str = "Envelope<";

/// Each place in `text` drawing an envelope as it is read.
fn read(text: &str) -> usize {
    let bare: String = text.split_whitespace().collect();
    bare.match_indices(AS_READ)
        .filter(|(at, _)| {
            bare.get(at + AS_READ.len()..)
                .and_then(|rest| rest.split(')').next())
                .is_some_and(|drawn| drawn.contains(ENVELOPE))
        })
        .count()
}

/// A shape drawn as it is read calls a field optional that every answer carries, so each
/// answer's is drawn by `Envelope::sent`.
#[test]
fn no_answer_is_described_as_it_is_read() {
    let found: Vec<String> = sources()
        .into_iter()
        .filter(|(path, _)| !test_only(path))
        .filter(|(_, text)| read(production(text)) > 0)
        .map(|(path, _)| path.display().to_string())
        .collect();

    assert!(
        found.is_empty(),
        "these describe an answer as it is read; draw it with Envelope::sent: {found:?}"
    );
}

#[test]
fn an_envelope_drawn_as_it_is_read_is_found_however_it_is_written() {
    assert_eq!(read("schema_for!(Envelope<Alert>)"), 1);
    assert_eq!(
        read("schemars::schema_for!(\n    model::Envelope<Alert>,\n)"),
        1
    );
    assert_eq!(read("schema_for!(Minting); Envelope::<Alert>::sent()"), 0);
}
