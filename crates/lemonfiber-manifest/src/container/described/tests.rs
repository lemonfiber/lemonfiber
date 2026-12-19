use super::{draws_nothing, undescribed, LONGEST_DESCRIPTION};

#[test]
fn one_paragraph_of_plain_text_describes() {
    assert_eq!(
        undescribed("The VPN provider the tunnel goes through."),
        None
    );
    assert_eq!(undescribed(&"a".repeat(LONGEST_DESCRIPTION)), None);
    assert_eq!(
        undescribed("Der Anbieter, über den der Tunnel läuft — 🔒"),
        None
    );
}

#[test]
fn nothing_at_all_is_refused() {
    assert!(undescribed("  ").is_some_and(|why| why.contains("says nothing")));
}

#[test]
fn a_description_longer_than_the_most_is_refused() {
    let long = "a".repeat(LONGEST_DESCRIPTION + 1);
    assert_eq!(
        undescribed(&long),
        Some(format!(
            "is {} characters long, and a description holds at most {LONGEST_DESCRIPTION}",
            LONGEST_DESCRIPTION + 1
        ))
    );
}

#[test]
fn a_line_break_a_tab_a_control_and_what_draws_nothing_are_refused() {
    for (text, hidden) in [
        ("one\ntwo", "U+000A"),
        ("one\ttwo", "U+0009"),
        ("one\u{1b}[2Jtwo", "U+001B"),
        ("one\u{202e}two", "U+202E"),
        ("one\u{200b}two", "U+200B"),
        ("one\u{e0041}two", "U+E0041"),
    ] {
        assert!(
            undescribed(text).is_some_and(|why| why.starts_with(&format!("holds {hidden};"))),
            "{text:?}"
        );
    }
}

#[test]
fn only_what_draws_nothing_draws_nothing() {
    assert!(draws_nothing('\u{ad}'));
    assert!(draws_nothing('\u{fe0f}'));
    assert!(!draws_nothing('a'));
    assert!(!draws_nothing(' '));
}
