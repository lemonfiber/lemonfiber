//! A run of the service whose file is written that is still going: a replacement and its undo
//! wait for it, and touch nothing where it does not end.

use super::stopping::{beside, noting};
use super::*;
use crate::app::putting_back::Agreed;
use crate::error::codes::life::RUN_STILL_GOING;
use crate::ports::docker::{Health, Lifecycle};
use lemonfiber_fixtures::support::Reporting;

/// `ctx`'s engine running the upstream once, as a run on its schedule does.
fn running_once(ctx: &mut Ctx) {
    ctx.seams.engine =
        Arc::new(Reporting::holding(&["komga"], Lifecycle::Running, Health::None).running_once());
}

#[tokio::test(start_paused = true)]
async fn a_replacement_a_run_stands_in_the_way_of_changes_nothing() {
    let (mut ctx, before) = beside("rotate-behind-a-run", Lifecycle::Running).await;
    let told = noting(&mut ctx, None);
    running_once(&mut ctx);

    let rotated = rotating(&ctx).await;

    let why = refusal(rotated.as_ref()).unwrap_or_default();
    assert!(why.contains("komga"), "{rotated:?}");
    assert_eq!(minted(&ctx), Some(before.clone()));
    assert_eq!(read(&starting_of(&ctx)), settled(&before));
    assert!(told.lock().is_ok_and(|told| told.is_empty()));
}

#[tokio::test(start_paused = true)]
async fn an_undo_a_run_stands_in_the_way_of_puts_nothing_back() {
    let (mut ctx, before) = beside("undo-behind-a-run", Lifecycle::Running).await;
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let _ = rotating(&ctx).await;
    let after = minted(&ctx).unwrap_or_default();
    assert_ne!(after, before);
    let run = seeded_in(&ctx).map(|change| change.at);
    let told = noting(&mut ctx, None);
    running_once(&mut ctx);

    let undone = crate::app::putting_back::undo(&ctx, run, &Agreed::Unasked).await;

    assert_eq!(
        undone.as_ref().err().map(|why| why.code),
        Some(RUN_STILL_GOING),
        "{undone:?}"
    );
    assert_eq!(minted(&ctx), Some(after.clone()));
    assert_eq!(read(&starting_of(&ctx)), settled(&after));
    assert!(told.lock().is_ok_and(|told| told.is_empty()));
}
