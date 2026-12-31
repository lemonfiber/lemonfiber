//! A link an answer gives out, taken off the screen whole.

use super::super::errand::tests::sending;
use super::super::{Acting, Press, Stage, Wanted};
use super::{showing, text};
use crate::acting::errand::Given;
use crate::acting::reading::LINK;
use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::{Invitation, InvitationEntry};

/// Where somebody chooses a password, as long as a real one is.
fn a_link() -> String {
    format!("http://192.168.1.20:5056/invitation/{}", "k7Q".repeat(14))
}

/// The screen once a reset came to a link.
fn reset() -> Option<Acting> {
    let mut acting = Acting::opened();
    acting.stage = Stage::Doing {
        errand: sending("reissue")?,
        given: Given::named("ana".to_owned()),
    };
    acting.came_to(Ok(Outcome::Invitation(Invitation {
        entry: InvitationEntry {
            link: Some(a_link()),
            ..InvitationEntry::default()
        },
        ..crate::render::tests::invited()
    })));
    Some(acting)
}

/// What a press puts on the terminal with the screen out of the way.
fn aside(acting: &mut Acting) -> Vec<String> {
    match acting.pressed(&Press::Typed(LINK)) {
        Wanted::Aside(said) => said,
        other => vec![format!("{other:?}")],
    }
}

/// A selection over a box takes its frame along, and one over a folded line its break. So the
/// link is had alone on one line, over the code of that same link, and the box says how.
#[test]
fn a_link_is_had_alone_on_a_line_over_its_code() {
    let mut acting = reset().unwrap_or_else(Acting::opened);
    assert!(
        showing(&acting).contains("l shows each link alone, to copy or to scan"),
        "{}",
        showing(&acting)
    );

    let said = aside(&mut acting);

    assert_eq!(said.first(), Some(&a_link()));
    let code: Vec<String> = crate::render::qr::rows(&a_link(), crate::say::folding())
        .unwrap_or_default()
        .iter()
        .map(|row| format!("  {row}"))
        .collect();
    assert!(!code.is_empty(), "a link this long still draws");
    assert!(
        said.windows(code.len()).any(|rows| rows == code.as_slice()),
        "{said:?}"
    );
    assert!(
        showing(&acting).contains("what it came to"),
        "the answer is still open afterwards"
    );
}

/// An answer gives out more than one link, and each is had the same way, in turn.
#[test]
fn pressed_again_it_is_the_next_link() {
    let mut acting = reset().unwrap_or_else(Acting::opened);
    let address = crate::render::tests::invited().address;

    let first = aside(&mut acting);
    let mut later = Vec::new();
    while later.last() != first.first() && later.len() < 5 {
        later.extend(aside(&mut acting).into_iter().next());
    }

    assert!(later.contains(&address), "{later:?}");
    assert_eq!(later.last(), first.first());
}

/// The code needs more rows than a box on a terminal of 24 has, and a camera reads none of a
/// code cut by its edge. The box says so in its place.
#[test]
fn a_code_the_box_cannot_hold_whole_is_not_drawn_in_part() {
    let mut acting = reset().unwrap_or_else(Acting::opened);
    let mut read = String::new();
    for _ in 0..80 {
        let pane = acting.pane(14, 54).map(|pane| pane.lines);
        read.extend(pane.unwrap_or_default().iter().map(text));
        acting.pressed(&Press::Forward);
    }

    assert!(
        read.contains("This box has no room for the code."),
        "{read}"
    );
    assert!(!read.contains('\u{2588}'), "{read}");
}

/// Where an answer gives out nothing to copy the key is like any other.
#[test]
fn with_no_link_the_key_closes_the_answer_like_any_other() {
    let mut acting = Acting::opened();
    acting.stage = Stage::Came(super::super::reading::Reading::of(vec!["done".to_owned()]));
    assert!(!showing(&acting).contains("alone, to copy"));

    assert_eq!(acting.pressed(&Press::Typed(LINK)), Wanted::Nothing);
    assert!(matches!(acting.stage, Stage::Idle));
}
