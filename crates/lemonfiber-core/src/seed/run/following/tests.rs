use std::sync::Arc;

use super::{left, moved_aloud, outstanding, HELD_TO_WHAT_IS_INSTALLED};
use crate::error::Remedy;
use crate::model::Unsettled;
use crate::seed::State;
use crate::update::run::Moved;

/// A step left as `why`.
fn unsettled(step: &str, why: &str) -> Unsettled {
    Unsettled {
        step: step.to_owned(),
        why: why.to_owned().into(),
        remedy: Remedy::new("Try it again"),
    }
}

/// A move that was `taken`, leaving `unsettled`.
fn moved(taken: bool, unsettled: Vec<Unsettled>) -> Moved {
    Moved {
        plugin: "gate".to_owned(),
        service: "gate".to_owned(),
        from: None,
        taken,
        why: None,
        unsettled,
    }
}

/// A step that came through leaves nothing, and any other says why in the part's own words
/// and what to do: a refusal is put right as it says rather than only tried again.
#[test]
fn a_step_is_left_only_where_it_did_not_come_through() {
    let why = || "the table changed by hand".to_owned();
    for (state, action) in [
        (State::Skipped { reason: why() }, "Try it again"),
        (State::Failed { detail: why() }, "Where it says what to do"),
        (State::Refused { reason: why() }, "Where it says what to do"),
        (State::Unmatched { reason: why() }, "Match its release"),
    ] {
        let said = outstanding(state).unwrap_or_else(|| unreachable!("it did not come through"));
        assert_eq!(said.0, why());
        assert!(said.1.action.starts_with(action), "{said:?}");
        assert_eq!(said.1.detail.as_deref(), Some("lemonfiber seed"));
    }
    for state in [
        State::Wired,
        State::AlreadyWired,
        State::WouldWire {
            yours: None,
            ours: None,
        },
    ] {
        assert!(outstanding(state).is_none());
    }
}

/// The last move taken holds the same steps to what is installed then, so what it left stands
/// in place of what was left before it, and every other step stays as it was left.
#[test]
fn the_last_move_taken_says_what_is_left_of_the_steps_it_held_again() {
    let [routes, monitors, _] = HELD_TO_WHAT_IS_INSTALLED;
    let earlier = || {
        vec![
            unsettled("The dashboard", "it was closed"),
            unsettled(routes, "first"),
        ]
    };

    let untouched = left(earlier(), [moved(false, Vec::new())].iter());
    let settled = left(
        earlier(),
        [
            moved(true, vec![unsettled(monitors, "second")]),
            moved(true, Vec::new()),
            moved(false, Vec::new()),
        ]
        .iter(),
    );
    let replaced = left(
        earlier(),
        [moved(true, vec![unsettled(routes, "last")])].iter(),
    );

    assert_eq!(untouched, earlier());
    assert_eq!(settled, vec![unsettled("The dashboard", "it was closed")]);
    assert_eq!(
        replaced,
        vec![
            unsettled("The dashboard", "it was closed"),
            unsettled(routes, "last"),
        ]
    );
}

/// An act refused after it moved plugins says what the last move taken left, and nothing
/// where that one left nothing.
#[tokio::test]
async fn an_act_refused_after_a_move_says_what_the_move_left() {
    let [routes, _, _] = HELD_TO_WHAT_IS_INSTALLED;
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let ctx = crate::test_support::a_context()
        .build()
        .with_narrator(heard.clone() as Arc<dyn crate::ports::Narrator>);

    moved_aloud(&ctx, &[moved(true, Vec::new())]).await;
    assert!(heard.said().is_empty(), "{:?}", heard.said());

    moved_aloud(
        &ctx,
        &[moved(true, vec![unsettled(routes, "it was closed")])],
    )
    .await;
    let said = heard.said().join("\n");
    assert!(
        said.contains(routes) && said.contains("it was closed") && said.contains("Try it again"),
        "{said}"
    );
}
