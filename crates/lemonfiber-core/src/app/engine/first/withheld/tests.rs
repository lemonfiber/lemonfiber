use super::{first_start, held as held_by, longest_first, text, wiring};
use crate::model::{FirstStart, Unchecked, Unclaimed, Unstopped};
use crate::plugin::{FailingAsDeclared, Proving, Verdict};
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
        State::Observed {
            reason: format!("refused {long}"),
        },
        State::Kept {
            path: format!("refused {long}"),
        },
        State::Conflicted {
            yours: Some(format!("refused {long}")),
            ours: format!("refused {long}"),
        },
        State::WouldWire {
            yours: Some(format!("refused {long}")),
            ours: None,
        },
        State::NotGranted {
            credential: format!("refused {long}"),
            cure: format!("refused {long}"),
        },
        State::Restarted {
            service: "answering".to_owned(),
            left: Some(format!("refused {long}")),
        },
        State::Wired,
    ];
    assert_eq!(states.len(), 11);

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

    assert_eq!(said.len(), 11);
    assert!(
        said.iter()
            .all(|one| !one.is_empty() && !one.contains("keptforthe")),
        "{said:?}"
    );
    assert_eq!(
        said.iter()
            .filter(|one| one.contains("refused <withheld>"))
            .count(),
        10
    );
}

#[test]
fn a_state_with_no_words_of_its_own_is_left_as_it_is() {
    let states = [
        State::Wired,
        State::Restarted {
            service: "keptforthe".to_owned(),
            left: None,
        },
        State::AlreadyWired,
        State::Drifted,
        State::Stale,
        State::Adopted,
        State::Unmanaged,
        State::WouldAdopt,
        State::TakenBack,
        State::WouldTakeBack,
    ];
    assert_eq!(states.len(), 10);

    let said: Vec<State> = states
        .iter()
        .cloned()
        .map(|state| {
            wiring(
                Some(&held()),
                Wiring::settled("Answering claimed".to_owned(), state),
            )
            .state
        })
        .collect();

    assert_eq!(said, states);
}

/// What a first start came to, with `long` in every word an adapter, an upstream or the
/// engine may have written into it.
fn written_into(long: &str) -> FirstStart {
    let proving = |came_to: Verdict| Proving {
        proof: "answering-speaks".to_owned(),
        establishes: "it speaks".to_owned(),
        of: Some("answering".to_owned()),
        asks: "GET /about".to_owned(),
        why: "it says so".to_owned(),
        came_to: Some(came_to),
    };
    let declared = |place: Option<String>| FailingAsDeclared {
        fixture: "recorded".to_owned(),
        constraint: lemonfiber_plugin::vocabulary::Constraint::Status,
        place,
        held: format!("body {long}"),
        reason: "declared".to_owned(),
    };
    FirstStart {
        claimed: vec![Wiring::settled(
            "Answering claimed".to_owned(),
            State::Failed {
                detail: format!("refused {long}"),
            },
        )],
        unclaimed: vec![Unclaimed {
            service: "answering".to_owned(),
            adapter: Some("answering-adapter".to_owned()),
            why: format!("refused {long}"),
        }],
        unchecked: vec![Unchecked {
            service: "answering".to_owned(),
            adapter: "answering-adapter".to_owned(),
            why: format!("it said {long}"),
        }],
        proved: vec![
            proving(Verdict::Failed {
                faults: vec![format!("body {long}")],
            }),
            proving(Verdict::Unproven {
                why: format!("body {long}"),
            }),
            proving(Verdict::Open {
                why: format!("body {long}"),
            }),
            proving(Verdict::FailingAsDeclared {
                declared: vec![declared(Some(format!("at {long}"))), declared(None)],
            }),
            proving(Verdict::Passed),
        ],
        stopped: vec!["answering".to_owned()],
        unstopped: vec![Unstopped {
            service: "answering".to_owned(),
            because: format!("it said {long}"),
        }],
        unasked: Some(format!("it said {long}")),
    }
}

#[test]
fn every_word_of_a_first_start_has_each_held_value_withheld() {
    let held = held();
    let long = held.first().cloned().unwrap_or_default();

    let said = first_start(Some(&held), written_into(&long));

    let words = serde_json::to_string(&said).unwrap_or_default();
    assert!(words.contains("<withheld>"), "{words}");
    assert!(
        !words.contains("keptforthe"),
        "a held value was left in a first start"
    );
    assert_eq!(said.proved.len(), 5);
    assert_eq!(said.stopped, ["answering"]);
}

#[test]
fn a_first_start_over_a_store_that_cannot_be_read_has_every_word_written_into_it_withheld_whole() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("withheld-unreadable");
    let env = dir.join(".env");
    assert!(std::fs::create_dir_all(dir.join(crate::config::paths::SECRETS)).is_ok());
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env),
            ..crate::config::Settings::default()
        })
        .build();

    let held = held_by(&ctx);
    let said = first_start(held.as_deref(), written_into("anything"));

    assert!(held.is_none());
    let words = serde_json::to_string(&said).unwrap_or_default();
    assert!(!words.contains("anything"), "{words}");
    assert_eq!(said.unasked.as_deref(), Some("<withheld>"));
    assert_eq!(
        said.unclaimed.first().map(|one| one.why.as_str()),
        Some("<withheld>")
    );
}

#[test]
fn held_values_of_one_length_are_each_kept_in_one_order_and_a_short_one_is_not() {
    let values = ["bbbb", "aaaa", "cc", "dddddd", "aaaa"]
        .map(str::to_owned)
        .to_vec();

    assert_eq!(longest_first(values), ["dddddd", "aaaa", "bbbb"]);
}
