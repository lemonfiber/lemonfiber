use super::{longest_first, text, wiring};
use crate::seed::{Severity, State, Wiring};

/// A value the store holds, and a longer one that begins with it.
fn held() -> Vec<String> {
    let short = ["kept", "for", "the"].concat();
    let long = format!("{short}-claim-and-more");
    longest_first(vec![short, long, "abc".to_owned()])
}

#[test]
fn a_held_value_inside_a_longer_one_leaves_nothing_of_the_longer_one() {
    let held = held();
    let long = held.first().cloned().unwrap_or_default();
    assert_eq!(held.len(), 2, "{held:?}");
    assert!(long.ends_with("-claim-and-more"));

    let said = text(
        Some(&held),
        &format!("signed in as {long}, then as keptforthe"),
    );

    assert_eq!(said, "signed in as <withheld>, then as <withheld>");
}

#[test]
fn every_word_of_a_wiring_has_each_held_value_withheld() {
    let held = held();
    let long = held.first().cloned().unwrap_or_default();
    let mut claimed = Wiring::settled(
        format!("{long} claimed"),
        State::Failed {
            detail: format!("refused {long}"),
        },
    );
    claimed.escalate(format!("open to {long}"), format!("reset {long}"));

    let said = wiring(Some(&held), claimed);

    let words = serde_json::to_string(&said).unwrap_or_default();
    assert!(!words.is_empty());
    assert!(
        !words.contains("keptforthe"),
        "a held value was left in a wiring"
    );
    assert_eq!(said.connection, "<withheld> claimed");
    assert_eq!(
        said.state,
        State::Failed {
            detail: "refused <withheld>".to_owned()
        }
    );
    assert_eq!(
        said.severity,
        Severity::Warning {
            breakage: "open to <withheld>".to_owned(),
            remediation: "reset <withheld>".to_owned(),
        }
    );
}

#[test]
fn where_nothing_says_what_is_held_every_word_an_adapter_wrote_is_withheld_whole() {
    let mut claimed = Wiring::settled(
        "Trackarr claimed".to_owned(),
        State::Refused {
            reason: "an echo of anything".to_owned(),
        },
    );
    claimed.escalate("open to anything".to_owned(), "reset anything".to_owned());

    let said = wiring(None, claimed);

    assert_eq!(text(None, "an echo of anything"), "<withheld>");
    assert_eq!(said.connection, "Trackarr claimed");
    assert_eq!(
        said.state,
        State::Refused {
            reason: "<withheld>".to_owned()
        }
    );
    assert_eq!(
        said.severity,
        Severity::Warning {
            breakage: "<withheld>".to_owned(),
            remediation: "<withheld>".to_owned(),
        }
    );
}

#[test]
fn every_word_an_adapter_may_have_written_has_each_held_value_withheld() {
    let held = held();
    let long = held.first().cloned().unwrap_or_default();
    let states = [
        State::Failed {
            detail: format!("refused {long}"),
        },
        State::Refused {
            reason: format!("refused {long}"),
        },
        State::Skipped {
            reason: format!("refused {long}"),
        },
        State::Unmatched {
            reason: format!("refused {long}"),
        },
        State::Wired,
    ];
    assert_eq!(states.len(), 5);

    let said: Vec<String> = states
        .into_iter()
        .map(|state| {
            wiring(
                Some(&held),
                Wiring::settled("Answering claimed".to_owned(), state),
            )
        })
        .map(|wiring| serde_json::to_string(&wiring).unwrap_or_default())
        .collect();

    assert_eq!(said.len(), 5);
    assert!(
        said.iter()
            .all(|one| !one.is_empty() && !one.contains("keptforthe")),
        "{said:?}"
    );
    assert_eq!(
        said.iter()
            .filter(|one| one.contains("refused <withheld>"))
            .count(),
        4
    );
}

#[test]
fn held_values_of_one_length_are_each_kept_in_one_order_and_a_short_one_is_not() {
    let values = ["bbbb", "aaaa", "cc", "dddddd", "aaaa"]
        .map(str::to_owned)
        .to_vec();

    assert_eq!(longest_first(values), ["dddddd", "aaaa", "bbbb"]);
}
