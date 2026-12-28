//! What the scraper keeps of its own wakes.

use std::time::Duration;

use super::super::{answered, store, MetricsAction, UNWRITABLE, WAKE};
use super::{exporting, SONARR};
use crate::app::Ctx;
use crate::error::codes;
use crate::test_support::{nowhere, woke};

/// Scrape on a machine that is set up, for one wake and half the wait to the next.
async fn scraped(ctx: &Ctx, long: Duration) {
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(std::fs::write(env, "").is_ok());
    let ran = tokio::time::timeout(long, answered(ctx, MetricsAction::Scrape)).await;
    assert!(ran.is_err(), "the scraper goes on");
}

#[tokio::test(start_paused = true)]
async fn a_wake_that_keeps_what_it_read_is_completed_though_a_target_did_not_answer() {
    let (_project, ctx) = exporting("metrics-wakes");
    scraped(&ctx, WAKE / 2).await;
    assert_eq!(woke(&ctx, "metrics"), (true, None));
    let kept = store::at(&ctx).unwrap_or_default();
    let today = ctx.stamp().day().unwrap_or_else(|| unreachable!());
    assert!(store::day(&kept, SONARR, today).last_scrape().is_some());
}

#[tokio::test(start_paused = true)]
async fn a_wake_that_cannot_keep_anything_comes_to_nothing_and_says_so() {
    let (_project, mut ctx) = exporting("metrics-wakes-nowhere");
    ctx.settings.stack_dir = None;
    scraped(&ctx, WAKE / 2).await;
    assert_eq!(woke(&ctx, "metrics"), (false, Some(UNWRITABLE.to_owned())));
}

#[tokio::test(start_paused = true)]
async fn a_wake_that_cannot_read_the_stack_comes_to_nothing_and_says_so() {
    let (_project, mut ctx) = exporting("metrics-wakes-stackless");
    ctx.stack = nowhere();
    scraped(&ctx, WAKE / 2).await;
    let (completed, why) = woke(&ctx, "metrics");
    assert!(!completed);
    assert!(why.is_some_and(|why| codes::every_declared()
        .iter()
        .any(|declared| declared.meaning() == why)));
}

/// The scraper that holds the store keeps the wakes, so one waiting beside it says nothing.
#[tokio::test(start_paused = true)]
async fn a_scraper_waiting_for_the_store_says_nothing_of_the_one_that_holds_it() {
    let (_project, ctx) = exporting("metrics-wakes-beside");
    let kept = store::at(&ctx).unwrap_or_default();
    let lock = store::held(&kept);
    assert!(lock.is_some());
    scraped(&ctx, WAKE + WAKE / 2).await;
    assert_eq!(woke(&ctx, "metrics"), (false, None));
}
