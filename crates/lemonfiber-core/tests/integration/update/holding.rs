//! What an update does with a change to a service the stack holds back.

use std::sync::Arc;

use super::{CURATOR_BEHIND, Coming, Kept, Machine, asking, behind, ctx, pulled, reported};

use lemonfiber_core::app::{Waiting, dispatch};
use lemonfiber_core::ports::docker::{Health, Lifecycle};
use lemonfiber_core::update::State;
use lemonfiber_fixtures::support::Reporting;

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

/// A service running from before the stack held it back is stopped for the backup and
/// started by nothing after it, which the report says with what it waits for; one no longer
/// running that the stack holds back from nothing is not named.
#[tokio::test]
async fn an_update_names_each_service_it_stopped_that_the_stack_holds_back_and_why() {
    let running = Reporting::holding(
        &["gluetun", "navidrome"],
        Lifecycle::Running,
        Health::Healthy,
    );
    let machine = Machine::coming(Coming::Answering).beside(Arc::new(running));
    let archive = Kept::writing(true);
    let context = ctx(&machine, behind(&[("sonarr", CURATOR_BEHIND)]), &archive);

    let report = reported(dispatch(asking(true, Waiting::Never), &context).await);

    let stayed = report.map(|report| report.stayed_down).unwrap_or_default();
    assert_eq!(
        stayed
            .iter()
            .map(|one| one.service.as_str())
            .collect::<Vec<_>>(),
        ["gluetun"]
    );
    assert!(
        stayed
            .iter()
            .all(|one| one.because.why().starts_with("gluetun waits for ")),
        "{stayed:?}"
    );
    let brought_back: Vec<Vec<String>> = machine
        .asked()
        .into_iter()
        .filter(|argv| argv.iter().any(|word| word == "navidrome"))
        .collect();
    assert!(
        matches!(brought_back.as_slice(), [argv] if !argv.iter().any(|word| word == "gluetun")),
        "what ran is started again by name, and nothing else: {:?}",
        machine.asked()
    );
}
