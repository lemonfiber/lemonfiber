//! A part already there before a start that does not address it: left alone where it was
//! running, and where the engine could not say what it held or it was paused or restarting,
//! asked who holds it, and left alone only where lemonfiber or somebody else does.

use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::{Question, Reporting};

use super::{
    answering, asked_at, but_unpublished, claiming, stopped_the_part, Machine, ADAPTER, CLAIM,
    OWNER, READY,
};
use crate::app::engine::first::started;
use crate::app::engine::Containers;
use crate::model::FirstStart;
use crate::ports::docker::{Health, Lifecycle};
use crate::seed::State;

/// What the engine held before a start, as `machine` reads it where the engine cannot say,
/// and where it holds the part and its adapter paused.
async fn what_ran_before(machine: &Machine) -> (Containers, Containers) {
    let mut unlisted = machine.ctx.clone();
    unlisted.seams.engine = Arc::new(Reporting::absent().refusing(&[Question::List]));
    let mut pausing = machine.ctx.clone();
    pausing.seams.engine = Arc::new(Reporting::holding(
        &["answering", ADAPTER],
        Lifecycle::Paused,
        Health::None,
    ));
    let (unread, paused) = (
        Containers::read(&unlisted).await,
        Containers::read(&pausing).await,
    );
    assert!(unread.unread());
    assert!(!paused.unread() && paused.live("answering") && !paused.ran("answering"));
    (unread, paused)
}

#[tokio::test(start_paused = true)]
async fn a_part_already_held_that_a_start_does_not_address_is_neither_claimed_nor_stopped() {
    let http = answering(&["ours"], &["ours"]);
    let machine = claiming("unrelated-held", http.clone());
    let (unread, paused) = what_ran_before(&machine).await;
    let elsewhere = ["elsewhere".to_owned()];

    let after_unread = started(&machine.ctx, &unread, &elsewhere).await;
    let after_paused = started(&machine.ctx, &paused, &elsewhere).await;

    assert_eq!(but_unpublished(after_unread), FirstStart::default());
    assert_eq!(but_unpublished(after_paused), FirstStart::default());
    assert!(asked_at(&http, OWNER) >= 1);
    assert_eq!(asked_at(&http, CLAIM), 0);
    assert!(!machine.runner.ran("stop"), "{:?}", machine.runner.seen());
}

#[tokio::test(start_paused = true)]
async fn an_open_part_a_start_does_not_address_is_claimed_where_what_ran_is_not_known() {
    let http = answering(&["ours", "ours"], &["open", "open"]);
    let machine = claiming("unrelated-open", http.clone());
    let (unread, paused) = what_ran_before(&machine).await;
    let elsewhere = ["elsewhere".to_owned()];

    let after_unread = started(&machine.ctx, &unread, &elsewhere).await;
    let after_paused = started(&machine.ctx, &paused, &elsewhere).await;

    for first in [&after_unread, &after_paused] {
        assert_eq!(
            first
                .claimed
                .iter()
                .map(|wiring| &wiring.state)
                .collect::<Vec<_>>(),
            vec![&State::Wired],
            "{first:?}"
        );
        assert!(first.unclaimed.is_empty(), "{first:?}");
    }
    assert_eq!(asked_at(&http, CLAIM), 2);
}

#[tokio::test(start_paused = true)]
async fn a_part_running_before_a_start_that_does_not_address_it_is_not_asked() {
    let http = answering(&["ours"], &["open"]);
    let machine = claiming("unrelated-running", http.clone());
    let before = Containers::read(&machine.ctx).await;
    assert!(before.ran("answering"));

    let first = started(&machine.ctx, &before, &["elsewhere".to_owned()]).await;

    assert_eq!(first, FirstStart::default());
    assert_eq!(asked_at(&http, OWNER) + asked_at(&http, CLAIM), 0);
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_adapter_cannot_say_who_holds_it_is_claimed_or_stopped() {
    let http = Fake::by_path_in_turn(vec![
        (READY, vec![Answer::reply(200, "true")]),
        (OWNER, vec![Answer::reply(500, "it fell over")]),
        (CLAIM, vec![Answer::reply(500, "it fell over")]),
    ]);
    let machine = claiming("unrelated-unanswered", http.clone());
    let (unread, _) = what_ran_before(&machine).await;

    let first = started(&machine.ctx, &unread, &["elsewhere".to_owned()]).await;

    assert_eq!(
        first
            .unclaimed
            .iter()
            .map(|one| one.service.as_str())
            .collect::<Vec<_>>(),
        vec!["answering"],
        "{first:?}"
    );
    assert!(asked_at(&http, OWNER) >= 1);
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_still_settling_is_waited_on_and_claimed() {
    let http = answering(&["ours"], &["settling", "open"]);
    let machine = claiming("unrelated-settling", http.clone());
    let (_, paused) = what_ran_before(&machine).await;

    let first = started(&machine.ctx, &paused, &["elsewhere".to_owned()]).await;

    assert_eq!(
        first
            .claimed
            .iter()
            .map(|wiring| &wiring.state)
            .collect::<Vec<_>>(),
        vec![&State::Wired],
        "{first:?}"
    );
    assert!(first.unclaimed.is_empty(), "{first:?}");
    assert_eq!(asked_at(&http, CLAIM), 1);
}

/// Where the engine cannot say what runs either, the part is named still running, since
/// stopping it needs what is installed or what runs.
#[tokio::test(start_paused = true)]
async fn a_start_that_cannot_read_what_is_installed_to_ask_leaves_the_part_unclaimed() {
    for (name, unlisted) in [
        ("unrelated-unread", false),
        ("unrelated-unread-unlisted", true),
    ] {
        let http = answering(&["ours"], &["ours"]);
        let mut machine = claiming(name, http.clone());
        let (unread, _) = what_ran_before(&machine).await;
        machine.ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::at(0);
        if unlisted {
            machine.ctx.seams.engine = Arc::new(Reporting::absent().refusing(&[Question::List]));
        }
        assert!(machine.ctx.stack.manifest().is_ok());
        assert!(crate::seed::run::read_watched(&machine.ctx).is_err());

        let first = started(&machine.ctx, &unread, &["elsewhere".to_owned()]).await;

        assert!(
            first.unclaimed.iter().any(|one| one.service == "answering"
                && one.why.starts_with("who holds it could not be asked")),
            "{name}: {first:?}"
        );
        assert_eq!(asked_at(&http, CLAIM), 0, "{name}");
        let seen = machine.runner.seen();
        if unlisted {
            assert!(
                first.unstopped.iter().any(|one| one.service == "answering"),
                "{name}: {first:?}"
            );
        } else {
            assert!(stopped_the_part(&seen), "{name}: {seen:?}");
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_adapter_cannot_be_asked_who_holds_it_is_stopped_unclaimed() {
    let http = answering(&["ours"], &["ours"]);
    let machine = claiming("unrelated-unasked", http.clone());
    let project = machine
        .document
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    assert!(std::fs::remove_file(crate::plugin::key_file(&project, ADAPTER)).is_ok());
    let (unread, _) = what_ran_before(&machine).await;

    let first = started(&machine.ctx, &unread, &["elsewhere".to_owned()]).await;

    assert!(
        first.unclaimed.iter().any(|one| one.service == "answering"),
        "{first:?}"
    );
    assert_eq!(first.claimed.len(), 1, "{first:?}");
    assert!(
        first
            .claimed
            .iter()
            .all(|one| matches!(one.state, State::Skipped { .. })),
        "{first:?}"
    );
    assert_eq!(asked_at(&http, OWNER), 0);
    assert_eq!(asked_at(&http, CLAIM), 0);
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}
