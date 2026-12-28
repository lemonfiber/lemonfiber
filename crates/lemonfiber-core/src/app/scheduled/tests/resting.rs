//! What keeps a run-and-exit service from running while an operation has the stack stopped.

use super::super::resting::{rested, Rested};
use super::*;
use crate::error::codes::life::RUN_STILL_GOING;
use crate::error::Problem;

/// An engine holding the media server as `lifecycle` says, and a run of `once` that is going.
fn engine(lifecycle: Lifecycle, once: &[&str]) -> Arc<Reporting> {
    let runs = Reporting::holding(once, Lifecycle::Running, Health::None).running_once();
    Arc::new(Reporting::holding(&["jellyfin"], lifecycle, Health::Healthy).alongside(runs))
}

/// Every run-and-exit service of `ctx`, or of `among`, kept from running for a backup.
async fn resting(ctx: &Ctx, among: Option<&[String]>) -> Result<Rested, Box<Problem>> {
    let claim = crate::app::engine::claimed(&ctx.clone().rehearsing(), "backup")
        .await
        .unwrap_or_else(|why| unreachable!("a rehearsal claims nothing: {why:?}"));
    rested(ctx, &claim, "backup", among).await
}

/// Whether a run of the service could start now.
fn free(ctx: &Ctx) -> bool {
    kept::locked(&directory(ctx), "configarr").is_ok_and(|lock| lock.is_some())
}

/// While an operation keeps a service from running, a run that falls due and one asked for
/// say so and what comes of them, and once it is done the service runs again.
#[tokio::test]
async fn a_service_kept_from_running_says_for_what_and_runs_again_after() {
    let scratch = Scratch::new("kept-from-running");
    let (ctx, runner) = holding(&scratch, "* * * * *", true, spoke(""));
    let kept_from = resting(&ctx, None).await;
    assert!(kept_from.is_ok());

    for (now, after) in [
        (false, "its times are looked at again once that is done"),
        (true, "ask for the run again once that is done"),
    ] {
        let report = run(&ctx, "configarr", now)
            .await
            .unwrap_or_else(|why| unreachable!("looked at: {why:?}"));
        let held = report.held.unwrap_or_default();
        assert!(held.contains("(backup)") && held.contains(after), "{held}");
        assert!(report.ran.is_none());
    }
    assert!(!ran_once(&runner));

    drop(kept_from);
    let report = run(&ctx, "configarr", true)
        .await
        .unwrap_or_else(|why| unreachable!("ran: {why:?}"));
    assert!(report.held.is_none() && ran_once(&runner), "{report:?}");
}

/// An operation cut off while it waits gives every lock back.
#[tokio::test(start_paused = true)]
async fn an_operation_that_is_cut_off_keeps_nothing_from_running() {
    let scratch = Scratch::new("cut-off");
    let (mut ctx, _) = holding(&scratch, "@daily", true, spoke(""));
    ctx.seams.engine = engine(Lifecycle::Running, &["tidying"]);

    let cut = tokio::time::timeout(Duration::from_secs(5), resting(&ctx, None)).await;

    assert!(cut.is_err());
    assert!(free(&ctx));
}

/// The operation goes on once the run that was going has ended.
#[tokio::test(start_paused = true)]
async fn a_run_that_ends_in_time_is_waited_for() {
    let scratch = Scratch::new("ends-in-time");
    let (ctx, _) = holding(&scratch, "@daily", true, spoke(""));
    let lock = kept::locked(&directory(&ctx), "configarr")
        .unwrap_or_else(|why| unreachable!("opened: {why:?}"));
    let ending = async {
        tokio::time::sleep(Duration::from_secs(30)).await;
        drop(lock);
    };

    let (kept_from, ()) = tokio::join!(resting(&ctx, None), ending);

    assert!(kept_from.is_ok());
    assert!(!free(&ctx));
}

/// A run that does not end is named with nothing held, whether its lock says it goes or its
/// container alone does, which a killed lemonfiber leaves behind.
#[tokio::test(start_paused = true)]
async fn a_run_that_does_not_end_refuses_the_operation_by_name() {
    let scratch = Scratch::new("does-not-end");
    let (mut ctx, _) = holding(&scratch, "@daily", true, spoke(""));
    let lock = kept::locked(&directory(&ctx), "configarr")
        .unwrap_or_else(|why| unreachable!("opened: {why:?}"));
    let by_lock = resting(&ctx, None).await.err();
    drop(lock);
    ctx.seams.engine = engine(Lifecycle::Running, &["configarr"]);
    let by_container = resting(&ctx, None).await.err();

    for (refused, stops) in [(by_lock, false), (by_container, true)] {
        let refused = refused.unwrap_or_else(|| unreachable!("refused"));
        assert_eq!(refused.code, RUN_STILL_GOING);
        assert!(refused.summary.contains("configarr"), "{refused:?}");
        assert_eq!(
            refused
                .remedies
                .iter()
                .any(|one| one.detail.as_deref() == Some("docker stop id-configarr")),
            stops,
            "{refused:?}"
        );
    }
    assert!(free(&ctx));
}

/// A rehearsal, a stack that is stopped already and a machine with nothing configured hold
/// nothing.
#[tokio::test]
async fn what_stops_nothing_holds_nothing() {
    let scratch = Scratch::new("holds-nothing");
    let (ctx, _) = holding(&scratch, "@daily", true, spoke(""));
    let mut stopped = ctx.clone();
    stopped.seams.engine = engine(Lifecycle::Exited, &[]);
    let mut unconfigured = ctx.clone();
    unconfigured.settings.env_file = None;

    for quiet in [ctx.clone().rehearsing(), stopped, unconfigured] {
        let kept_from = resting(&quiet, None).await;
        assert!(kept_from.is_ok());
        assert!(free(&ctx));
    }
}

/// An operation on some services keeps those from running and waits for no other.
#[tokio::test]
async fn an_operation_on_other_services_leaves_a_run_alone() {
    let scratch = Scratch::new("others");
    let (mut ctx, _) = holding(&scratch, "@daily", true, spoke(""));
    ctx.seams.engine = engine(Lifecycle::Running, &["configarr"]);

    let kept_from = resting(&ctx, Some(&["jellyfin".to_owned()])).await;

    assert!(kept_from.is_ok());
    assert!(free(&ctx));
}

/// A lock that cannot be opened refuses the operation before anything stops.
#[tokio::test]
async fn a_lock_that_cannot_be_opened_refuses_the_operation() {
    let scratch = Scratch::new("unopened");
    let (ctx, _) = holding(&scratch, "@daily", true, spoke(""));
    let _ = std::fs::create_dir_all(directory(&ctx).join("configarr.lock"));

    assert!(resting(&ctx, None).await.is_err());
}
