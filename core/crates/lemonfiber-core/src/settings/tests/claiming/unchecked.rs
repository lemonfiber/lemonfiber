//! A part lemonfiber's record says it holds, whose adapter cannot say who does, named
//! unchecked by every act that starts it: a key entered, a setting changed, and a start of
//! services alone.

use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{asked_at, claiming, claiming_from, entered, stopped_the_part, Machine};
use super::{waiting_for_a_region, CLAIM, OWNER, READY};
use crate::seed::run::owning::FIELD;

/// The machine `machine` makes of `name`, lemonfiber's record saying it holds the part,
/// whose adapter says its upstream answers and errs when asked who holds it.
fn recorded(name: &str, machine: impl FnOnce(&str, Arc<Fake>) -> Machine) -> (Machine, Arc<Fake>) {
    let http = Fake::by_path_in_turn(vec![
        (READY, vec![Answer::reply(200, "true")]),
        (CLAIM, vec![Answer::reply(200, "\"ours\"")]),
        (OWNER, vec![Answer::reply(500, "")]),
    ]);
    let machine = machine(name, http.clone());
    let mut baseline = crate::baseline::Baseline::new();
    baseline.record("answering", FIELD, "ours", machine.ctx.stamp());
    crate::seed::run::save_baseline(&machine.ctx, &baseline);
    (machine, http)
}

/// The services `unchecked` names.
fn named(unchecked: &[crate::model::Unchecked]) -> Vec<&str> {
    unchecked.iter().map(|one| one.service.as_str()).collect()
}

#[tokio::test(start_paused = true)]
async fn a_key_entered_names_each_part_it_started_and_left_unchecked() {
    let (machine, http) = recorded("unchecked-entered", claiming);

    let report = entered(&machine).await;

    let entering = report.ok().and_then(|one| one.entered);
    assert_eq!(
        entering.as_ref().map(|one| named(&one.unchecked)),
        Some(vec!["answering"]),
        "{entering:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), 0);
    assert!(!stopped_the_part(&machine.runner.seen()));
}

#[tokio::test(start_paused = true)]
async fn a_setting_changed_names_each_part_it_started_and_left_unchecked() {
    let (machine, http) = recorded("unchecked-changed", |name, http| {
        claiming_from(name, http, &waiting_for_a_region())
    });

    let report = super::super::changing::agreed(&machine.ctx, "answering:region", Some("eu")).await;

    let change = super::super::changing::change(report);
    assert!(
        change
            .as_ref()
            .is_some_and(|one| one.applied && one.starts.contains(&"answering".to_owned())),
        "{change:?}"
    );
    assert_eq!(
        change.as_ref().map(|one| named(&one.unchecked)),
        Some(vec!["answering"]),
        "{change:?}"
    );
    assert_eq!(asked_at(&http, CLAIM), 0);
    assert!(!stopped_the_part(&machine.runner.seen()));
}

#[tokio::test(start_paused = true)]
async fn a_start_of_services_alone_names_each_part_it_left_unchecked() {
    let (machine, http) = recorded("unchecked-alone", claiming);
    assert!(entered(&machine).await.is_ok());

    let alone = crate::app::engine::started_alone(&machine.ctx, &["answering".to_owned()]).await;

    let Ok((_, unchecked)) = alone else {
        unreachable!("the start was refused: {alone:?}")
    };
    assert_eq!(named(&unchecked), ["answering"]);
    assert_eq!(asked_at(&http, CLAIM), 0);
    assert!(!stopped_the_part(&machine.runner.seen()));
}
