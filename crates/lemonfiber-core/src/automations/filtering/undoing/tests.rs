use lemonfiber_fixtures::scratch::Scratch;

use super::super::{entry, store};
use crate::app::Ctx;
use crate::config::Settings;
use crate::error::codes::undo::CANNOT_SUCCEED;
use crate::instant::Instant;
use crate::journal::Change;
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
        Ok(Some(Change {
            at,
            ..entry(ctx, id, previous, current.cloned(), revision)
        }))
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

#[test]
fn a_filter_whose_name_another_took_since_is_left_and_named() {
    let ctx = machine("undo-filter-name-taken");
    made(&ctx, 1, "b", Some(&rule("b", "films")));
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let left = store::refiltered(&env, "a", Some(&rule("a", "films")), None);
    assert!(left.is_ok_and(|left| left.as_deref() == Some("the announce filter films")));
    assert_eq!(names(&ctx).len(), 1);
}
