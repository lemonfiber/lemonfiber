//! A record lemonfiber writes when it reads that it holds a part, read by a later start of
//! it: a part a start found lemonfiber's, whose adapter then cannot say who holds it, is
//! left running on that record rather than stopped; and a part found not lemonfiber's
//! earlier in a start is judged so by the rest of it, whatever its record kept.

use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Reporting;

use super::{asked_at, but_unpublished, claiming, stopped_the_part, ADAPTER, CLAIM, OWNER, READY};
use crate::app::engine::first::started;
use crate::app::engine::Containers;
use crate::ports::docker::{Health, Lifecycle};
use crate::seed::run::owning::{claimed_at_start, FIELD};

#[tokio::test(start_paused = true)]
async fn a_part_a_start_found_lemonfibers_is_left_running_by_a_later_start_that_cannot_ask() {
    let http = Fake::by_path_in_turn(vec![
        (READY, vec![Answer::reply(200, "true")]),
        (CLAIM, vec![Answer::reply(200, "\"ours\"")]),
        (
            OWNER,
            vec![Answer::reply(200, "\"ours\""), Answer::reply(500, "")],
        ),
    ]);
    let machine = claiming("chained-rebooted", http.clone());
    let mut restarting = machine.ctx.clone();
    restarting.seams.engine = Arc::new(Reporting::holding(
        &["answering", ADAPTER],
        Lifecycle::Paused,
        Health::None,
    ));
    let before = Containers::read(&restarting).await;
    assert!(before.live("answering") && !before.ran("answering"));
    let recorded = || {
        let (baseline, _) = crate::seed::run::load_baseline(&machine.ctx).starting();
        baseline.expected("answering", FIELD).map(str::to_owned)
    };
    assert_eq!(recorded(), None);

    let first = started(&machine.ctx, &before, &[]).await;

    assert_eq!(but_unpublished(first), crate::model::FirstStart::default());
    assert_eq!(recorded().as_deref(), Some("ours"));

    let rebooted = started(&machine.ctx, &before, &[]).await;

    assert!(rebooted.unclaimed.is_empty(), "{rebooted:?}");
    assert!(
        rebooted
            .unchecked
            .iter()
            .map(|one| one.service.as_str())
            .eq(["answering"]),
        "{rebooted:?}"
    );
    assert!(crate::app::engine::first::refused(&rebooted).is_ok());
    assert_eq!(asked_at(&http, CLAIM), 0);
    assert_eq!(recorded().as_deref(), Some("ours"));
    let seen = machine.runner.seen();
    assert!(!stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_found_not_lemonfibers_earlier_in_the_start_is_judged_so_whatever_its_record_kept() {
    let http = Fake::by_path_in_turn(vec![
        (READY, vec![Answer::reply(200, "true")]),
        (CLAIM, vec![Answer::reply(200, "\"ours\"")]),
        (OWNER, vec![Answer::reply(500, "")]),
    ]);
    let machine = claiming("chained-revoked", http);
    let mut baseline = crate::baseline::Baseline::new();
    baseline.record("answering", FIELD, "ours", machine.ctx.stamp());
    crate::seed::run::save_baseline(&machine.ctx, &baseline);
    let started = ["answering".to_owned()];

    let kept = claimed_at_start(&machine.ctx, &started, (None, &[])).await;
    let revoked = claimed_at_start(&machine.ctx, &started, (None, &started)).await;

    let (Ok(kept), Ok(revoked)) = (kept, revoked) else {
        unreachable!("what is installed could not be read")
    };
    assert!(
        kept.iter()
            .map(|one| (one.part.as_str(), one.unconfirmed))
            .eq([("answering", true)]),
        "kept its record"
    );
    assert!(
        revoked
            .iter()
            .map(|one| (one.part.as_str(), one.unconfirmed))
            .eq([("answering", false)]),
        "found not lemonfiber's"
    );
}
