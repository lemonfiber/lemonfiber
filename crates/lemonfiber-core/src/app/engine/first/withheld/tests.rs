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

    let said = text(&held, &format!("signed in as {long}, then as keptforthe"));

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

    let said = wiring(&held, claimed);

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
