//! What an update does with a change to a service the stack holds back.

use super::{asking, ctx, pulled, reported, Coming, Kept, Machine};

use lemonfiber_core::app::{dispatch, Waiting};
use lemonfiber_core::update::State;

#[tokio::test]
async fn an_update_whose_every_change_is_held_back_moves_nothing_and_names_each() {
    let pin = lemonfiber_fixtures::stack::pinned("gluetun");
    assert!(pin.is_some(), "the stack declares gluetun");
    let behind = pin.map_or_else(Vec::new, |pin| {
        let older = if pin.tag.starts_with('v') {
            "v0.0.1"
        } else {
            "0.0.1"
        };
        vec![pulled(&pin.image, older)]
    });
    let machine = Machine::coming(Coming::Answering);
    let archive = Kept::writing(true);
    let context = ctx(&machine, behind, &archive);

    let report = reported(dispatch(asking(true, Waiting::Never), &context).await);

    assert_eq!(
        report.as_ref().map(|report| report.held.clone()),
        Some(vec!["gluetun".to_owned()])
    );
    assert_eq!(
        report.as_ref().map(|report| (
            report.state,
            report.changes.len(),
            report.applied.len(),
            report.backup.is_none()
        )),
        Some((State::UpdatesAvailable, 1, 0, true))
    );
    assert_eq!(archive.written(), 0, "nothing was captured");
    assert_eq!(machine.asked(), Vec::<Vec<String>>::new(), "nothing ran");
}
