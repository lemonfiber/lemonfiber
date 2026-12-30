use lemonfiber_fixtures::scratch::Scratch;

use super::super::{entry, store, OPERATION};
use super::{refiltered, UNDOING};
use crate::app::Ctx;
use crate::config::Settings;
use crate::error::codes::undo::CANNOT_SUCCEED;
use crate::instant::Instant;
use crate::journal::{Change, Kind};
use crate::ports::service::AnnounceRule;

fn machine(name: &str) -> Ctx {
    let scratch = Scratch::named(name);
    let dir = scratch.to_path_buf();
    let _ = std::fs::create_dir_all(dir.join("config"));
    let _ = std::fs::write(dir.join("config").join(".env"), "");
    crate::test_support::a_context()
        .holding(scratch)
        .settings(Settings {
            env_file: Some(dir.join("config").join(".env")),
            stack_dir: Some(dir.join("data").join("stack")),
            ..Settings::default()
        })
        .build()
}

fn rule(id: &str, name: &str) -> AnnounceRule {
    AnnounceRule {
        id: id.to_owned(),
        ..crate::test_support::an_announce_rule(name)
    }
}

/// Make the filter `id` what `current` is, `at` that second, and answer when.
fn made(ctx: &Ctx, at: u64, id: &str, current: Option<&AnnounceRule>) -> Instant {
    let at = Instant::from_seconds(at);
    let kept = store::amended(ctx, &mut |filters| {
        let (previous, revision) = filters.settle(id, current.cloned());
        let current = current.cloned();
        Ok(vec![entry(
            (at, OPERATION),
            id,
            previous,
            current,
            revision,
        )])
    });
    assert!(kept.is_ok(), "{kept:?}");
    at
}

fn names(ctx: &Ctx) -> Vec<String> {
    store::kept(ctx)
        .map(|kept| kept.iter().map(|one| one.rule.name.clone()).collect())
        .unwrap_or_default()
}

async fn undone(ctx: &Ctx, at: Instant) -> Result<(), crate::error::Code> {
    crate::app::putting_back::undo(ctx, Some(at))
        .await
        .map(drop)
        .map_err(|problem| problem.code)
}

#[tokio::test]
async fn an_undo_that_would_give_two_filters_one_name_is_refused_and_changes_nothing() {
    let renamed = machine("undo-filter-renamed");
    made(&renamed, 1, "a", Some(&rule("a", "films")));
    let moved = made(&renamed, 2, "a", Some(&rule("a", "movies")));
    made(&renamed, 3, "b", Some(&rule("b", "films")));
    assert_eq!(undone(&renamed, moved).await, Err(CANNOT_SUCCEED));
    assert_eq!(names(&renamed), ["movies", "films"]);

    let removed = machine("undo-filter-removed");
    made(&removed, 1, "a", Some(&rule("a", "films")));
    let gone = made(&removed, 2, "a", None);
    made(&removed, 3, "b", Some(&rule("b", "films")));
    assert_eq!(undone(&removed, gone).await, Err(CANNOT_SUCCEED));
    assert_eq!(names(&removed), ["films"]);
}

#[tokio::test]
async fn changes_to_a_filter_are_put_back_one_after_another() {
    let ctx = machine("undo-filter-in-turn");
    let first = made(&ctx, 1, "a", Some(&rule("a", "films")));
    let second = made(&ctx, 2, "a", Some(&rule("a", "movies")));
    assert_eq!(undone(&ctx, first).await, Err(CANNOT_SUCCEED));
    assert_eq!(undone(&ctx, second).await, Ok(()));
    assert_eq!(names(&ctx), ["films"]);
    assert_eq!(undone(&ctx, first).await, Ok(()));
    assert!(names(&ctx).is_empty());
}

#[tokio::test]
async fn a_run_holding_two_changes_of_one_filter_goes_back_whole() {
    let ctx = machine("undo-filter-two-in-one");
    made(&ctx, 1, "a", Some(&rule("a", "films")));
    let both = made(&ctx, 1, "a", Some(&rule("a", "movies")));
    assert_eq!(undone(&ctx, both).await, Ok(()));
    assert!(names(&ctx).is_empty());
}

#[tokio::test]
async fn an_undo_is_refused_where_the_filters_are_not_as_the_run_left_them_or_cannot_be_read() {
    let ctx = machine("undo-filter-drifted");
    let at = made(&ctx, 1, "a", Some(&rule("a", "films")));
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let kept_at = env.with_file_name(crate::config::paths::ANNOUNCE_FILTERS);
    assert!(std::fs::remove_file(&kept_at).is_ok());
    assert_eq!(undone(&ctx, at).await, Err(CANNOT_SUCCEED));
    assert!(std::fs::write(&kept_at, "{").is_ok());
    assert_eq!(undone(&ctx, at).await, Err(CANNOT_SUCCEED));
}

/// The refusal [`refiltered`] is handed the words of.
fn left(target: &str, why: &str) -> crate::error::Problem {
    crate::error::Problem::declared(CANNOT_SUCCEED, format!("{target}: {why}"))
}

/// Every change the journal of `ctx` holds.
fn journal(ctx: &Ctx) -> Vec<Change> {
    crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .map(|journal| journal.changes().to_vec())
        .unwrap_or_default()
}

/// Put back the last change of `ctx`, as an undo does once it was judged.
fn last_put_back(ctx: &Ctx, run: &[Change]) -> Result<(), Box<crate::error::Problem>> {
    let run: Vec<&Change> = run.iter().collect();
    refiltered(ctx, &run, Instant::from_seconds(9), &left)
}

#[test]
fn a_filter_that_changed_after_it_was_judged_is_left_and_so_is_every_other_of_the_run() {
    let ctx = machine("undo-filter-changed-since");
    made(&ctx, 1, "a", Some(&rule("a", "films")));
    let run = journal(&ctx);
    made(&ctx, 2, "a", Some(&rule("a", "movies")));
    let refused = last_put_back(&ctx, &run);
    assert!(refused.is_err_and(|refused| refused.code == CANNOT_SUCCEED));
    assert_eq!(names(&ctx), ["movies"]);
    assert_eq!(journal(&ctx).len(), 2);
}

#[tokio::test]
async fn an_undo_that_would_leave_two_filters_made_from_one_original_is_refused() {
    let ctx = machine("undo-filter-one-original");
    let copy = |id: &str, name: &str| AnnounceRule {
        original: Some(crate::ports::service::AnnounceOriginal {
            id: "7".to_owned(),
            name: "by hand".to_owned(),
            was_on: true,
        }),
        ..rule(id, name)
    };
    made(&ctx, 1, "a", Some(&copy("a", "films")));
    let gone = made(&ctx, 2, "a", None);
    made(&ctx, 3, "b", Some(&copy("b", "movies")));
    assert_eq!(undone(&ctx, gone).await, Err(CANNOT_SUCCEED));
    assert_eq!(names(&ctx), ["movies"]);
}

#[tokio::test]
async fn an_undo_whose_run_ended_after_the_filter_was_put_back_is_recorded_and_blocks_nothing() {
    let ctx = machine("undo-filter-crashed");
    let first = made(&ctx, 1, "a", Some(&rule("a", "films")));
    made(&ctx, 2, "a", Some(&rule("a", "movies")));
    let run = journal(&ctx).split_off(1);
    assert!(last_put_back(&ctx, &run).is_ok());

    let entry = journal(&ctx).pop();
    assert!(entry.is_some_and(|entry| entry.operation == UNDOING
        && matches!(&entry.kind, Kind::Filtered { current: Some(rule), revision: Some(_), .. }
            if rule.name == "films")));
    assert_eq!(undone(&ctx, first).await, Ok(()));
    assert!(names(&ctx).is_empty());
}

#[test]
fn an_undo_the_journal_does_not_take_puts_no_filter_back() {
    let ctx = machine("undo-filter-unjournalled");
    made(&ctx, 1, "a", Some(&rule("a", "films")));
    let run = journal(&ctx);
    let at = crate::app::targets::layout(&ctx)
        .map(|paths| paths.journal())
        .unwrap_or_default();
    assert!(std::fs::remove_file(&at).is_ok());
    assert!(std::fs::create_dir(&at).is_ok());
    assert!(last_put_back(&ctx, &run).is_err());
    assert_eq!(names(&ctx), ["films"]);
}
