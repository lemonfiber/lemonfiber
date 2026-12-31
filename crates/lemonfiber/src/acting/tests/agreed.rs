//! From the key that opens the errands to the one command that resets somebody or takes them
//! out of the household.

use super::super::errand::tests::listed;
use super::super::errand::KEY;
use super::super::{Acting, Press, Wanted};
use super::{onto, showing};
use lemonfiber_core::app::{AskedWhere, Command, Outcome};
use lemonfiber_core::model::{HouseholdRemoval, Invitation};

/// The name a reading gave itself.
const OFFER: &str = "1a2b3c4d-5e6f7a8b-9c0d1e2f-6955e1a0";

/// The commands the screen hands the core as `action` is taken for ana, its reading comes back as
/// `reading`, and the yes to it is pressed three times over.
fn carried(action: &str, reading: Outcome) -> Vec<Command> {
    let mut acting = Acting::opened();
    let mut carried = Vec::new();
    acting.pressed(&Press::Typed(KEY));
    onto(&mut acting, &listed(action));
    acting.pressed(&Press::Accept);
    let typed = "ana".chars().map(Press::Typed);
    for press in typed.chain([Press::Accept]) {
        if let Wanted::Carry(command) = acting.pressed(&press) {
            carried.push(command);
        }
    }
    acting.came_to(Ok(reading));
    assert!(showing(&acting).contains("ana?"), "{}", showing(&acting));
    for _ in 0..3 {
        if let Wanted::Carry(command) = acting.pressed(&Press::Typed('y')) {
            carried.push(command);
        }
    }
    carried
}

/// A reset is read once and made once: the reading names nothing, the yes is the name it gave
/// itself, and pressing yes again while it runs asks for nothing more.
#[test]
fn one_yes_is_one_reset() {
    let reading = Outcome::Invitation(Invitation {
        rehearsed: true,
        offer: Some(OFFER.to_owned()),
        ..crate::render::tests::invited()
    });

    let asked: Vec<_> = carried("reissue", reading)
        .into_iter()
        .filter_map(|command| match command {
            Command::Reissue(asked) => Some((asked.name, asked.agreement, asked.asked)),
            _ => None,
        })
        .collect();

    assert_eq!(
        asked,
        [
            ("ana".to_owned(), None, AskedWhere::Surface),
            (
                "ana".to_owned(),
                Some(OFFER.to_owned()),
                AskedWhere::Surface
            ),
        ]
    );
}

/// The same of a removal.
#[test]
fn one_yes_is_one_removal() {
    let reading = Outcome::Removal(HouseholdRemoval {
        offer: OFFER.to_owned(),
        ..crate::render::tests::removed()
    });
    let removal = |agreement: Option<&str>| Command::Remove {
        name: "ana".to_owned(),
        agreement: agreement.map(str::to_owned),
    };

    assert_eq!(
        carried("remove", reading),
        [removal(None), removal(Some(OFFER))]
    );
}
