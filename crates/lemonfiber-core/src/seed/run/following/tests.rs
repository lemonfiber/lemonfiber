use std::sync::Arc;

use super::{again, left, lost, moved_aloud, or_aloud, outstanding, HELD_TO_WHAT_IS_INSTALLED};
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
        watched: None,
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

/// What the outside watcher lost to each move is said after what the act lost before them,
/// and nothing is where none lost any.
#[test]
fn what_each_move_took_from_the_watcher_is_said_in_turn() {
    let losing = |said: &str| Moved {
        watched: Some(said.to_owned()),
        ..moved(true, Vec::new())
    };
    let moves = [losing("second"), moved(true, Vec::new()), losing("third")];

    assert_eq!(
        lost(Some("first".to_owned()), moves.iter()).as_deref(),
        Some("first. second. third")
    );
    assert_eq!(lost(None, [moved(true, Vec::new())].iter()), None);
}

/// A refusal names nothing the outside watcher lost before it, so that is said aloud, and an
/// act that held leaves it to its answer.
#[tokio::test]
async fn what_the_watcher_lost_before_a_refusal_is_said_aloud() {
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let ctx = crate::test_support::a_context()
        .build()
        .with_narrator(heard.clone() as Arc<dyn crate::ports::Narrator>);
    let refusal = || {
        crate::error::Problem::new(
            crate::error::codes::plugin::UNRECORDED,
            "It did not hold",
            "Nothing was written.",
            Remedy::new("Try it again"),
        )
    };

    assert!(or_aloud(&ctx, Ok(()), Some("its history")).await.is_ok());
    assert!(or_aloud(&ctx, Err::<(), _>(Box::new(refusal())), None)
        .await
        .is_err());
    assert!(heard.said().is_empty(), "{:?}", heard.said());

    let refused = or_aloud(&ctx, Err::<(), _>(Box::new(refusal())), Some("its history")).await;

    assert!(refused.is_err());
    assert_eq!(heard.said(), ["its history"]);
}

/// Once what a start started runs, each step that holds the stack to what is installed is tried
/// again, and what is left of it is what that came to; every other step stays as it was left.
#[tokio::test]
async fn a_start_tries_what_a_move_before_it_left_once_more() {
    let ctx = crate::test_support::a_context().build();
    let steps = HELD_TO_WHAT_IS_INSTALLED
        .into_iter()
        .chain(["The dashboard"]);
    let mut steps: Vec<Unsettled> = steps.map(|step| unsettled(step, "it was off")).collect();
    let mut lost = Some("first".to_owned());

    again(&ctx, (&mut steps, &mut lost)).await;

    assert_eq!(steps, [unsettled("The dashboard", "it was off")]);
    assert_eq!(lost.as_deref(), Some("first"));
}
