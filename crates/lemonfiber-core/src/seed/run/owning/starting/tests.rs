use super::Asked;
use crate::seed::{State, Wiring};

/// A claim of `trackarr` that left it `state`.
fn asked(state: State) -> Asked {
    Asked {
        part: "trackarr".to_owned(),
        adapter: "trackarr-adapter".to_owned(),
        wiring: Wiring::settled("trackarr claimed".to_owned(), state),
        unconfirmed: false,
        unready: None,
        beside: Vec::new(),
    }
}

#[test]
fn a_part_lemonfiber_or_somebody_else_holds_is_left_running() {
    for state in [
        State::Wired,
        State::AlreadyWired,
        State::Refused {
            reason: "theirs".to_owned(),
        },
        State::WouldWire {
            yours: None,
            ours: None,
        },
    ] {
        assert_eq!(asked(state.clone()).unheld(), None, "{state:?}");
    }
}

#[test]
fn a_part_nobody_trusted_holds_is_said_with_why() {
    let cases = [
        (
            State::Failed {
                detail: "it failed".to_owned(),
            },
            "it failed",
        ),
        (
            State::Skipped {
                reason: "no code".to_owned(),
            },
            "no code",
        ),
        (
            State::Unmatched {
                reason: "nothing fills it".to_owned(),
            },
            "nothing fills it",
        ),
        (
            State::Drifted,
            "nobody holds trackarr, so whoever reaches it first can take it",
        ),
    ];
    for (state, why) in cases {
        assert_eq!(
            asked(state.clone())
                .unheld()
                .map(|why| why.why())
                .as_deref(),
            Some(why),
            "{state:?}"
        );
        assert_eq!(asked(state.clone()).unchecked(), None, "{state:?}");
    }
}

#[test]
fn a_part_lemonfiber_holds_by_its_record_that_could_not_be_checked_is_said_unchecked() {
    let failed = State::Failed {
        detail: "its adapter did not answer".to_owned(),
    };
    let unconfirmed = Asked {
        unconfirmed: true,
        unready: None,
        beside: Vec::new(),
        ..asked(failed)
    };

    assert_eq!(unconfirmed.unheld(), None);
    assert_eq!(
        unconfirmed.unchecked().map(|why| why.why()).as_deref(),
        Some("its adapter did not answer")
    );
    let held = Asked {
        unconfirmed: true,
        unready: None,
        beside: Vec::new(),
        ..asked(State::AlreadyWired)
    };
    assert_eq!(held.unchecked(), None);
}
