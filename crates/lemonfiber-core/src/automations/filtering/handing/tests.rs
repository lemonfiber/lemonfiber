use std::time::Duration;

use lemonfiber_fixtures::announcing::{by_hand, Watched};

use super::super::tests::{drafted, journal, machine, rules};
use super::super::{changed, holds_of, own, refiltered, saved, waiting, Named, OPERATION};
use super::*;
use crate::instant::Instant;
use crate::journal::Change;
use crate::model::OriginalState;

/// The words of a refused undo.
fn refused(run: &str, target: &str, why: &str) -> crate::error::Problem {
    let code = crate::error::codes::undo::CANNOT_SUCCEED;
    crate::error::Problem::declared(code, format!("{run}, {target}: {why}"))
}

/// Save `films`, taking over what `watcher` holds as `7` where `over`.
async fn kept(ctx: &Ctx, watcher: &Watched, over: bool) {
    watcher.silent(&[]);
    let holds = holds_of(watcher).await.ok();
    let replaced = over.then(|| Named {
        id: "7".to_owned(),
        revision: None,
    });
    let saved = saved(
        ctx,
        &drafted("films"),
        replaced.as_ref(),
        holds.as_ref(),
        false,
    );
    assert!(saved.is_ok(), "{saved:?}");
}

/// Put back the newest `runs` changes the journal holds, newest first.
fn undone(ctx: &Ctx, runs: usize) {
    for change in journal(ctx).iter().rev().take(runs) {
        let run: [&Change; 1] = [change];
        let undone = refiltered(ctx, &run, (Instant::from_seconds(9), "the run"), refused);
        assert!(undone.is_ok(), "{undone:?}");
    }
}

/// What of the filters kept is not handed over, and why.
async fn handed_over(ctx: &Ctx, watcher: &Watched) -> Option<String> {
    handed(ctx, watcher)
        .await
        .and_then(|settling| settling.short)
}

fn on_and_off(films: bool, by_hand: bool) -> Vec<(String, bool)> {
    let mut held = vec![("by hand".to_owned(), by_hand)];
    held.extend(films.then(|| ("films".to_owned(), true)));
    held
}

#[tokio::test]
async fn nothing_kept_asks_the_watcher_nothing() {
    let ctx = machine("handing-nothing");
    let watcher = Watched::default();
    assert_eq!(handed(&ctx, &watcher).await, None);
    assert!(watcher.told().is_empty());
}

#[tokio::test]
async fn the_original_is_off_before_the_copy_is_handed_over_and_neither_step_is_taken_again() {
    let ctx = machine("handing-taken-over");
    let watcher = Watched::with(vec![by_hand("7", true)]);
    kept(&ctx, &watcher, true).await;
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    assert_eq!(watcher.told(), ["7 off", "holds films"]);
    assert_eq!(watcher.holds(), on_and_off(true, false));
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    assert_eq!(watcher.told(), ["holds films"]);
    assert!(!watcher.had_both());
}

#[tokio::test]
async fn a_copy_is_not_handed_over_until_the_watcher_answered_that_the_original_is_off() {
    let ctx = machine("handing-original-unanswered");
    let watcher = Watched::with(vec![by_hand("7", true)]);
    kept(&ctx, &watcher, true).await;
    watcher.silent(&["switch_original"]);
    assert!(handed_over(&ctx, &watcher).await.is_some());
    assert_eq!(watcher.told(), ["holds "]);
    assert_eq!(watcher.holds(), on_and_off(false, true));
    assert!(own(&ctx, None).iter().all(|(kept, _)| !kept.handed_over
        && kept.why.as_ref().is_some_and(|why| why.contains("by hand"))
        && kept
            .original
            .as_ref()
            .is_some_and(|one| one.state == OriginalState::Owed)));

    watcher.silent(&[]);
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    assert_eq!(watcher.told(), ["7 off", "holds films"]);
    assert!(own(&ctx, None).iter().all(|(kept, _)| kept.handed_over));
    assert!(!watcher.had_both());
}

#[tokio::test]
async fn an_undone_take_over_switches_the_original_on_only_once_the_copy_is_gone() {
    let ctx = machine("handing-undone");
    let watcher = Watched::with(vec![by_hand("7", true)]);
    kept(&ctx, &watcher, true).await;
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    undone(&ctx, 1);
    let _ = watcher.told();

    watcher.silent(&["use_filters"]);
    assert!(handed_over(&ctx, &watcher).await.is_some());
    assert!(watcher.told().is_empty(), "the original waits for the copy");
    watcher.silent(&[]);
    watcher.refusing(true);
    assert_eq!(
        handed_over(&ctx, &watcher).await.as_deref(),
        Some("its database is locked")
    );
    assert_eq!(watcher.told(), ["holds "]);
    assert!(waiting(&ctx)
        .iter()
        .all(|one| !one.gone && one.original.is_some()));
    watcher.refusing(false);
    watcher.silent(&["switch_original"]);
    assert!(handed_over(&ctx, &watcher).await.is_some());
    assert_eq!(watcher.told(), ["holds "]);
    assert!(waiting(&ctx).iter().all(|one| one.gone));

    watcher.silent(&[]);
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    assert_eq!(watcher.told(), ["holds ", "7 on"]);
    assert_eq!(watcher.holds(), on_and_off(false, true));
    assert!(waiting(&ctx).is_empty());
    assert_eq!(handed(&ctx, &watcher).await, None);
    assert!(!watcher.had_both());
}

#[tokio::test]
async fn an_original_that_was_off_stays_off_when_the_take_over_is_undone() {
    let ctx = machine("handing-was-off");
    let watcher = Watched::with(vec![by_hand("7", false)]);
    kept(&ctx, &watcher, true).await;
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    undone(&ctx, 1);
    let _ = watcher.told();
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    assert_eq!(watcher.told(), ["holds "]);
    assert_eq!(watcher.holds(), on_and_off(false, false));
    assert!(waiting(&ctx).is_empty());
}

#[tokio::test]
async fn removing_a_copy_leaves_its_original_off_and_so_does_undoing_that_removal_and_back() {
    let ctx = machine("handing-copy-removed");
    let watcher = Watched::with(vec![by_hand("7", true)]);
    kept(&ctx, &watcher, true).await;
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    let id = rules(&ctx)
        .first()
        .map(|rule| rule.id.clone())
        .unwrap_or_default();
    assert!(changed(&ctx, (&id, None), false, &mut |_| Ok(None)).is_ok());
    let _ = watcher.told();
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    assert_eq!(watcher.told(), ["holds "]);

    undone(&ctx, 1);
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    assert_eq!(
        watcher.told(),
        ["holds films"],
        "it is off, so the copy works"
    );
    undone(&ctx, 1);
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    assert_eq!(watcher.told(), ["holds "]);
    assert_eq!(watcher.holds(), on_and_off(false, false));
}

#[tokio::test]
async fn a_copy_an_undo_brings_back_waits_for_an_original_somebody_switched_on() {
    let ctx = machine("handing-copy-back");
    let watcher = Watched::with(vec![by_hand("7", true)]);
    kept(&ctx, &watcher, true).await;
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    let id = rules(&ctx)
        .first()
        .map(|rule| rule.id.clone())
        .unwrap_or_default();
    assert!(changed(&ctx, (&id, None), false, &mut |_| Ok(None)).is_ok());
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    watcher.changed(|filters| {
        for one in filters {
            one.enabled = true;
        }
    });
    undone(&ctx, 1);
    let _ = watcher.told();
    let short = handed_over(&ctx, &watcher).await;
    assert!(short.is_some_and(|why| why.contains("switch that one off")));
    assert_eq!(
        watcher.told(),
        ["holds "],
        "nobody agreed to switch it off again"
    );
    watcher.silent(&["filters"]);
    assert!(handed_over(&ctx, &watcher).await.is_some());
    watcher.silent(&[]);
    watcher.changed(|filters| {
        for one in filters {
            one.enabled = false;
        }
    });
    let _ = watcher.told();
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    assert_eq!(watcher.told(), ["holds films"]);
    assert!(!watcher.had_both());
}

#[tokio::test]
async fn an_original_taken_over_again_before_it_was_on_again_is_known_to_have_been_on() {
    let chance = std::sync::Arc::new(lemonfiber_fixtures::ports::Chance::cycling());
    let ctx = machine("handing-again").with_random(chance);
    let watcher = Watched::with(vec![by_hand("7", true)]);
    kept(&ctx, &watcher, true).await;
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    undone(&ctx, 1);
    watcher.silent(&["switch_original"]);
    assert!(handed_over(&ctx, &watcher).await.is_some());
    kept(&ctx, &watcher, true).await;
    let _ = watcher.told();
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    assert_eq!(watcher.told(), ["7 off", "holds films"]);
    assert!(rules(&ctx)
        .iter()
        .all(|rule| rule.original.as_ref().is_some_and(|one| one.was_on)));
    assert!(!watcher.had_both());
}

#[tokio::test]
async fn an_original_on_again_or_gone_is_said_and_left_as_it_is() {
    let ctx = machine("handing-astray");
    let watcher = Watched::with(vec![by_hand("7", true)]);
    kept(&ctx, &watcher, true).await;
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    watcher.changed(|filters| {
        for one in filters.iter_mut().filter(|one| one.name == "by hand") {
            one.enabled = true;
        }
    });
    let _ = watcher.told();
    for how in ["both grab", "is gone"] {
        let astray = handed(&ctx, &watcher).await.map(|settling| settling.astray);
        assert!(
            astray
                .as_ref()
                .is_some_and(|astray| matches!(astray.as_slice(),
                [(name, said)] if name == "by hand" && said.contains(how))),
            "{astray:?}"
        );
        assert_eq!(watcher.told(), ["holds films"]);
        watcher.changed(|filters| filters.retain(|one| one.name != "by hand"));
    }
    watcher.silent(&["filters"]);
    let astray = handed(&ctx, &watcher).await.map(|settling| settling.astray);
    assert_eq!(astray, Some(Vec::new()));
}

#[tokio::test]
async fn a_filter_changed_in_the_watcher_is_put_back_and_says_when_and_one_changed_here_does_not() {
    let ctx = machine("handing-put-back");
    let watcher = Watched::default();
    kept(&ctx, &watcher, false).await;
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    let put_back = || {
        own(&ctx, None)
            .into_iter()
            .find_map(|(kept, _)| kept.put_back)
    };
    let id = rules(&ctx)
        .first()
        .map(|rule| rule.id.clone())
        .unwrap_or_default();
    let changing = changed(&ctx, (&id, None), false, &mut |filters| {
        let mut rule = filters.find(&id).map(|kept| kept.rule.clone());
        if let Some(rule) = rule.as_mut() {
            rule.priority = 4;
        }
        Ok(rule)
    });
    assert!(changing.is_ok());
    assert!(handed(&ctx, &watcher)
        .await
        .is_some_and(|settling| settling.changed));
    assert_eq!(put_back(), None);
    watcher.changed(|filters| {
        for one in filters {
            one.name = "mine".to_owned();
        }
    });
    assert!(handed(&ctx, &watcher)
        .await
        .is_some_and(|settling| settling.changed));
    assert_eq!(put_back(), Some(Instant::from_seconds(ctx.seconds())));
    assert!(handed(&ctx, &watcher)
        .await
        .is_some_and(|settling| !settling.changed));
}

#[tokio::test]
async fn a_filter_removed_in_the_watcher_is_made_again_and_says_when() {
    let ctx = machine("handing-made-again");
    let watcher = Watched::default();
    kept(&ctx, &watcher, false).await;
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    let put_back = || {
        own(&ctx, None)
            .into_iter()
            .find_map(|(kept, _)| kept.put_back)
    };
    assert_eq!(put_back(), None);
    watcher.changed(Vec::clear);
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    assert!(put_back().is_some());
}

#[tokio::test]
async fn a_filter_the_watcher_refuses_says_why_until_it_takes_it() {
    let ctx = machine("handing-refused");
    let watcher = Watched::default();
    kept(&ctx, &watcher, false).await;
    watcher.refusing(true);
    assert!(handed_over(&ctx, &watcher).await.is_some());
    let why = || own(&ctx, None).into_iter().find_map(|(kept, _)| kept.why);
    assert_eq!(why().as_deref(), Some("its database is locked"));
    watcher.refusing(false);
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    assert_eq!(why(), None);
}

#[tokio::test]
async fn a_filter_the_watcher_says_nothing_of_is_not_handed_over() {
    let ctx = machine("handing-unsaid");
    let watcher = Watched::default();
    kept(&ctx, &watcher, false).await;
    let given = store::kept(&ctx).unwrap_or_default();
    store::noted(&ctx, |filters| filters.answered(&given, &[], 1));
    assert!(own(&ctx, None)
        .iter()
        .all(|(kept, _)| !kept.handed_over && kept.why.is_some()));
}

#[tokio::test]
async fn a_rehearsal_only_asks_what_it_would_change() {
    let mut ctx = machine("handing-rehearsed");
    let watcher = Watched::with(vec![by_hand("7", true)]);
    kept(&ctx, &watcher, true).await;
    ctx.dry_run = true;
    let rehearsed = handed(&ctx, &watcher).await;
    assert!(rehearsed.is_some_and(|settling| settling.short.is_none()));
    assert_eq!(watcher.told(), ["holds  rehearsed"]);
    assert_eq!(watcher.holds(), on_and_off(false, true));
    watcher.silent(&["use_filters"]);
    assert!(handed_over(&ctx, &watcher).await.is_some());
}

#[tokio::test]
async fn a_hand_over_waits_for_the_one_before_it() {
    let ctx = machine("handing-turns");
    let short = Duration::from_millis(250);
    let first = turn(&ctx, short).await;
    assert!(first.is_ok());
    assert!(turn(&ctx, short).await.is_err());
    drop(first);
    assert!(turn(&ctx, short).await.is_ok());
    let mut nowhere = machine("handing-nowhere");
    nowhere.settings.env_file = None;
    assert!(turn(&nowhere, short).await.is_err());
}

#[tokio::test]
async fn a_record_that_cannot_be_read_hands_nothing_over() {
    let ctx = machine("handing-damaged");
    let watcher = Watched::default();
    kept(&ctx, &watcher, false).await;
    let at = super::super::tests::kept_at(&ctx);
    assert!(std::fs::write(at, "{").is_ok());
    assert!(handed_over(&ctx, &watcher).await.is_some());
    assert!(watcher.told().is_empty());
    assert!(journal(&ctx)
        .iter()
        .all(|change| change.operation == OPERATION));
}

#[tokio::test]
async fn a_watcher_that_switches_nothing_leaves_the_copy_out_and_an_undone_one_owed() {
    let ctx = machine("handing-deaf");
    let watcher = Watched::with(vec![by_hand("7", true)]);
    kept(&ctx, &watcher, true).await;
    watcher.deaf(true);
    let short = handed_over(&ctx, &watcher).await;
    assert!(short.is_some_and(|why| why.contains("films grabs nothing while by hand")));
    assert_eq!(watcher.holds(), on_and_off(false, true));
    watcher.deaf(false);
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    undone(&ctx, 1);
    watcher.deaf(true);
    assert_eq!(
        handed_over(&ctx, &watcher).await.as_deref(),
        Some("by hand was not switched on again")
    );
    watcher.deaf(false);
    assert_eq!(handed_over(&ctx, &watcher).await, None);
    assert_eq!(watcher.holds(), on_and_off(false, true));
    assert!(!watcher.had_both());
}

#[tokio::test(start_paused = true)]
async fn a_hand_over_whose_turn_does_not_come_says_so_and_asks_the_watcher_nothing() {
    let ctx = machine("handing-no-turn");
    let watcher = Watched::default();
    kept(&ctx, &watcher, false).await;
    let first = turn(&ctx, Duration::ZERO).await;
    assert!(first.is_ok());
    let short = handed_over(&ctx, &watcher).await;
    assert!(short.is_some_and(|why| why.contains("another hand-over")));
    assert!(watcher.told().is_empty());
}

#[test]
fn what_the_watcher_answered_is_noted_nowhere_where_the_filters_cannot_be_kept_or_read() {
    let mut ctx = machine("handing-unnoted");
    let at = super::super::tests::kept_at(&ctx);
    let _ = at.parent().map(std::fs::create_dir_all);
    assert!(std::fs::write(&at, "{").is_ok());
    store::noted(&ctx, |_| unreachable!("it cannot be read"));
    ctx.settings.env_file = None;
    store::noted(&ctx, |_| unreachable!("there is nowhere to keep it"));
}
