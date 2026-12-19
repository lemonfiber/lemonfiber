use super::{Checked, Checking, START_S};
use crate::container::tests::{plain, NONE};
use crate::container::Container;

fn command(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

fn commanded<'a>(command: Option<&'a [String]>, path: Option<&'a str>) -> Checking<'a> {
    Checking {
        commanded: true,
        path,
        command,
        timeout_s: None,
    }
}

fn broken(health: Checking<'_>) -> Vec<(String, String)> {
    Container {
        health: Some(health),
        ..plain(&NONE)
    }
    .broken()
}

fn named(found: &[(String, String)]) -> Vec<&str> {
    found.iter().map(|(at, _)| at.as_str()).collect()
}

#[test]
fn a_command_health_is_recorded_as_its_words_and_its_start_period() {
    let words = command(&["pg_isready", "-U", "trackarr"]);
    let health = Checking {
        timeout_s: Some(120),
        ..commanded(Some(&words), None)
    };

    assert_eq!(
        health.checked(),
        Some(Checked {
            command: words.clone(),
            start_s: 120
        })
    );
    assert_eq!(
        commanded(Some(&words), None)
            .checked()
            .map(|checked| checked.start_s),
        Some(START_S)
    );
    assert!(broken(health).is_empty());
}

#[test]
fn only_a_command_health_naming_a_command_is_recorded() {
    let words = command(&["redis-cli", "ping"]);
    let other = Checking {
        commanded: false,
        ..commanded(Some(&words), None)
    };

    assert_eq!(other.checked(), None);
    assert_eq!(commanded(None, None).checked(), None);
    assert_eq!(commanded(Some(&[]), None).checked(), None);
}

#[test]
fn a_command_health_without_a_command_or_with_a_path_is_refused_naming_the_health() {
    let words = command(&["pg_isready"]);

    assert_eq!(
        named(&broken(commanded(None, None))),
        ["service jellyfin.health"]
    );
    assert_eq!(
        named(&broken(commanded(Some(&[]), None))),
        ["service jellyfin.health.command"]
    );
    assert_eq!(
        named(&broken(commanded(Some(&words), Some("/health")))),
        ["service jellyfin.health.path"]
    );
}

#[test]
fn a_command_on_any_other_kind_is_refused_naming_the_health() {
    let words = command(&["pg_isready"]);
    let found = broken(Checking {
        commanded: false,
        ..commanded(Some(&words), None)
    });

    assert_eq!(named(&found), ["service jellyfin.health.command"]);
    assert!(
        found
            .iter()
            .all(|(_, why)| why.contains("kind = \"command\"")),
        "{found:?}"
    );
}

#[test]
fn each_entry_is_held_as_an_argument_is_a_literal_with_no_substitution() {
    let words = command(&["sh", "-c", "$PGPASSWORD", "{{secret}}", "", "a\nb"]);
    let found = broken(commanded(Some(&words), None));

    assert_eq!(
        named(&found),
        [
            "service jellyfin.health.command[2]",
            "service jellyfin.health.command[3]",
            "service jellyfin.health.command[4]",
            "service jellyfin.health.command[5]",
        ]
    );
}

#[test]
fn more_entries_than_a_service_is_started_with_are_refused() {
    let words: Vec<String> = (0..=crate::container::MOST_ARGS)
        .map(|at| format!("w{at}"))
        .collect();

    assert_eq!(
        named(&broken(commanded(Some(&words), None))),
        ["service jellyfin.health.command"]
    );
}
