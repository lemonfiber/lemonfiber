//! A size is written in one form: KiB, MiB, GiB or TiB, to one decimal, as
//! `lemonfiber_words::bytes::humanize` writes it.

use crate::source_tree::{crates_that_ship, in_a_crate_that_ships, shipped};

/// The units of a count taken in steps of a thousand.
const DECIMAL: &[&str] = &["kB", "KB", "MB", "GB", "TB", "PB"];

/// The catalogues whose own words state a preset's size an hour as a range.
const CATALOGUES: &[&str] = &[
    "crates/lemonfiber-ports/src/media.rs",
    "crates/lemonfiber-ports/src/media/preset.rs",
];

/// Whether `text` names a decimal unit, with or without its figure before it.
fn names_a_decimal_unit(text: &str) -> bool {
    text.split(|each: char| !each.is_ascii_alphanumeric())
        .map(|word| word.trim_start_matches(|each: char| each.is_ascii_digit()))
        .any(|word| DECIMAL.contains(&word))
}

/// Every text literal of a Rust file that names a decimal unit.
fn decimal_units(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut at = 0;
    for token in rustc_lexer::tokenize(source, rustc_lexer::FrontmatterAllowed::No) {
        let length = token.len as usize;
        let said = source.get(at..at + length).unwrap_or_default();
        at += length;
        if matches!(token.kind, rustc_lexer::TokenKind::Literal { .. })
            && names_a_decimal_unit(said)
        {
            found.push(said.to_owned());
        }
    }
    found
}

#[test]
fn no_size_is_written_in_a_decimal_unit() {
    let ships = crates_that_ship();
    let written: Vec<String> = shipped()
        .iter()
        .filter(|(path, _)| in_a_crate_that_ships(path, &ships))
        .filter(|(path, _)| !CATALOGUES.contains(&path.as_str()))
        .flat_map(|(path, source)| {
            decimal_units(source)
                .into_iter()
                .map(move |said| format!("{path}: {said}"))
        })
        .collect();
    assert!(
        written.is_empty(),
        "these write a size in a decimal unit; write it with \
         lemonfiber_words::bytes::humanize: {written:?}"
    );
}

#[test]
fn a_decimal_unit_is_found_in_a_text_and_nowhere_else() {
    let planted = r#"
        /// A disk of 4 GB.
        const GB: u64 = 1;
        let a = format!("{:.1} GB", 1.0);
        let b = "12MB/s";
        let c = "4.0 GiB of a GBP account";
    "#;
    assert_eq!(decimal_units(planted), [r#""{:.1} GB""#, r#""12MB/s""#]);
}

#[test]
fn each_catalogue_still_states_a_size() {
    let shipped = shipped();
    for path in CATALOGUES {
        let stated = shipped.get(*path).map(|source| decimal_units(source));
        assert!(
            stated.is_some_and(|found| !found.is_empty()),
            "{path} states no size in a decimal unit, so it needs no exception"
        );
    }
}
