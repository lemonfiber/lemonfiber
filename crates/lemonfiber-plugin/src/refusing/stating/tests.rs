use lemonfiber_manifest::container::LONGEST_DESCRIPTION;

use crate::refusing::tests::{said, speaking};

/// What a manifest whose service speaks `media.serve@1.1` and says `offers` is refused for of
/// what it says it offers.
fn refused(offers: &str) -> Vec<String> {
    said(&speaking(
        r#"["media.serve@1.1"]"#,
        &format!("offers = {offers}\n"),
    ))
    .into_iter()
    .filter(|one| one.contains(".offers"))
    .collect()
}

#[test]
fn a_service_offering_operations_of_the_minor_it_declares_is_not_refused_for_it() {
    for offers in [
        "{}",
        r#"{ "media.serve@1" = { operations = ["title", "astray"] } }"#,
        r#"{ "media.serve@1" = { operations = [] } }"#,
        r#"{ "media.serve@1" = { operations = ["title"], unshown = { title = "a licence" } } }"#,
    ] {
        assert_eq!(refused(offers), Vec::<String>::new(), "{offers}");
    }
}

#[test]
fn what_a_service_cannot_say_it_offers_is_refused_by_name() {
    for (offers, said) in [
        (
            r#"{ "media.serve@1" = { operations = ["title", "sessions"] } }"#,
            "media.serve@1 offers \"sessions\", which minor 1 of it does not hold",
        ),
        (
            r#"{ "media.serve@1" = { operations = ["tittle"] } }"#,
            "media.serve@1 offers \"tittle\", which minor 1 of it does not hold",
        ),
        (
            r#"{ "media.serve@1" = { operations = ["title"], unshown = { rescan = "x" } } }"#,
            "media.serve@1 says no recording shows \"rescan\", and does not offer it",
        ),
        (
            r#"{ "media.serve@1" = { operations = ["title"], unshown = { title = " " } } }"#,
            "media.serve@1 says no recording shows \"title\", and not why",
        ),
        (
            r#"{ "media.serve@1" = { operations = [] }, "owner.claim@1" = { operations = [] } }"#,
            "names \"owner.claim@1\", which the service does not speak",
        ),
    ] {
        let refused = refused(offers);
        assert!(
            matches!(&refused[..], [one] if one.contains(said)),
            "{offers}: {refused:?}"
        );
    }
}

#[test]
fn a_service_saying_what_it_offers_says_it_of_every_contract_it_speaks() {
    let refused = refused(r#"{ "media.serve@1.1" = { operations = ["title"] } }"#);
    assert_eq!(refused.len(), 2, "{refused:?}");
    assert!(
        refused
            .iter()
            .any(|one| one.contains("says nothing of media.serve@1, which the service speaks"))
    );
    assert!(
        refused
            .iter()
            .any(|one| one.contains("names \"media.serve@1.1\", which the service does not speak"))
    );
}

/// A character a diff cannot show is refused wherever `offers` can hold one: a contract, an
/// operation, and why no recording shows it.
#[test]
fn nothing_a_service_says_it_offers_carries_a_character_a_diff_cannot_show() {
    for (hidden, named) in [
        ("\\u202E", "U+202E"),
        ("\\u200B", "U+200B"),
        ("\\u001B", "U+001B"),
    ] {
        for (offers, at) in [
            (
                format!(
                    r#"{{ "media.serve@1" = {{ operations = ["title"], unshown = {{ title = "a{hidden}b" }} }} }}"#
                ),
                ".offers.media.serve@1.unshown.title: ",
            ),
            (
                format!(r#"{{ "media.serve@1" = {{ operations = ["ti{hidden}tle"] }} }}"#),
                ".offers.media.serve@1.operations: ",
            ),
            (
                format!(r#"{{ "media.{hidden}serve@1" = {{ operations = [] }} }}"#),
                "serve@1: ",
            ),
        ] {
            let refused = refused(&offers);
            assert!(
                refused
                    .iter()
                    .any(|one| one.contains(at) && one.contains(named)),
                "{offers}: {refused:?}"
            );
        }
    }
}

/// Why no recording shows an operation is held to the length of any description.
#[test]
fn why_no_recording_shows_an_operation_is_no_longer_than_a_description() {
    let saying = |length: usize| {
        refused(&format!(
            r#"{{ "media.serve@1" = {{ operations = ["title"], unshown = {{ title = "{}" }} }} }}"#,
            "a".repeat(length)
        ))
    };
    assert_eq!(saying(LONGEST_DESCRIPTION), Vec::<String>::new());
    let refused = saying(LONGEST_DESCRIPTION + 1);
    assert!(
        matches!(&refused[..], [one] if one.contains("it is 281 characters long")),
        "{refused:?}"
    );
}

/// Why no recording shows an operation is one line, as any description is.
#[test]
fn why_no_recording_shows_an_operation_holds_no_line_break_and_no_tab() {
    for (letter, named) in [("\\n", "U+000A"), ("\\t", "U+0009")] {
        let refused = refused(&format!(
            r#"{{ "media.serve@1" = {{ operations = ["title"], unshown = {{ title = "a{letter}b" }} }} }}"#
        ));
        assert!(
            matches!(&refused[..], [one] if one.contains(named)),
            "{letter}: {refused:?}"
        );
    }
}
