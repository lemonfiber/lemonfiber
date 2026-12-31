//! What keeps a run-and-exit service from running while an operation has the stack stopped.

use super::super::resting::{rested, still_going, Rested};
use super::*;
use crate::app::fixtures::{keeping, FakeArchive};
use crate::app::restore::{self, Consent, Kept};
use crate::backup::run::{backup, within};
use crate::backup::SCHEMA;
use crate::error::codes::backup::STILL_RUNNING;
use crate::error::codes::kept::IN_USE;
use crate::error::codes::life::RUN_STILL_GOING;
use crate::error::Problem;
use crate::stored::run::forget;
use lemonfiber_fixtures::erasing::Erasing;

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

/// A rehearsal and a machine with nothing configured hold nothing.
#[tokio::test]
async fn what_changes_nothing_holds_nothing() {
    let scratch = Scratch::new("holds-nothing");
    let (ctx, _) = holding(&scratch, "@daily", true, spoke(""));
    let mut unconfigured = ctx.clone();
    unconfigured.settings.env_file = None;

    for quiet in [ctx.clone().rehearsing(), unconfigured] {
        let kept_from = resting(&quiet, None).await;
        assert!(kept_from.is_ok());
        assert!(free(&ctx));
    }
}

/// A run that found the stack running may start its container after the stack stopped, so a
/// stack that is stopped is no reason to hold nothing.
#[tokio::test]
async fn a_stack_that_is_stopped_keeps_its_services_from_running_as_well() {
    let scratch = Scratch::new("stopped-holds");
    let (mut ctx, _) = holding(&scratch, "@daily", true, spoke(""));
    ctx.seams.engine = engine(Lifecycle::Exited, &[]);

    let kept_from = resting(&ctx, None).await;

    assert!(kept_from.is_ok());
    assert!(!free(&ctx));
}

/// A backup and a restore keep the service from running before they ask whether the stack
/// stands still, and give it back where they are refused.
#[tokio::test(start_paused = true)]
async fn a_backup_and_a_restore_wait_for_a_run_before_they_look() {
    let scratch = Scratch::new("before-they-look");
    let (ctx, _) = holding(&scratch, "@daily", true, spoke(""));
    let vault = Arc::new(FakeArchive::holding(env!("CARGO_PKG_VERSION"), SCHEMA));
    let ctx = keeping(ctx, &vault);
    let named = Kept::Named("lemonfiber-one.tar.gz".to_owned());
    let lock = kept::locked(&directory(&ctx), "configarr")
        .unwrap_or_else(|why| unreachable!("opened: {why:?}"));

    let backed_up = backup(&ctx, None).await.err();
    let restored = restore::run(&ctx, &named, false, (&Consent::Standing, None)).await;
    drop(lock);
    let looked = backup(&ctx, None).await.err();

    assert_eq!(backed_up.map(|why| why.code), Some(RUN_STILL_GOING));
    assert_eq!(restored.err().map(|why| why.code), Some(RUN_STILL_GOING));
    assert_eq!(looked.map(|why| why.code), Some(STILL_RUNNING));
    assert!(free(&ctx));
    assert!(vault.writes().is_empty() && vault.extractions().is_empty());
}

/// Removing everything lemonfiber keeps waits for a run as well, and takes nothing where it
/// does not end.
#[tokio::test(start_paused = true)]
async fn forgetting_everything_waits_for_a_run_and_takes_nothing_over_one() {
    let scratch = Scratch::new("forgetting");
    let (ctx, _) = holding(&scratch, "@daily", true, spoke(""));
    let eraser = Erasing::willing();
    let ctx = keeping(ctx, &Arc::new(FakeArchive::roomy())).with_eraser(eraser.clone());
    let lock = kept::locked(&directory(&ctx), "configarr")
        .unwrap_or_else(|why| unreachable!("opened: {why:?}"));

    let over_a_run = forget(&ctx, true, None).await.err();
    drop(lock);
    let over_a_service = forget(&ctx, true, None).await.err();

    assert_eq!(over_a_run.map(|why| why.code), Some(RUN_STILL_GOING));
    assert_eq!(over_a_service.map(|why| why.code), Some(IN_USE));
    assert!(eraser.asked().is_empty());
    assert!(free(&ctx));
}

/// The backup an operation makes while it keeps the service from running does not wait for
/// that operation.
#[tokio::test(start_paused = true)]
async fn a_backup_within_an_operation_does_not_wait_for_it() {
    let scratch = Scratch::new("within");
    let (mut ctx, _) = holding(&scratch, "@daily", true, spoke(""));
    ctx.seams.engine = engine(Lifecycle::Exited, &[]);
    let vault = Arc::new(FakeArchive::roomy());
    let ctx = keeping(ctx, &vault);
    let claim = crate::app::engine::claimed(&ctx.clone().rehearsing(), "update")
        .await
        .unwrap_or_else(|why| unreachable!("a rehearsal claims nothing: {why:?}"));
    let kept_from = rested(&ctx, &claim, "update", None).await;
    let began = tokio::time::Instant::now();

    let taken = within(&ctx, &claim, None).await;

    assert!(kept_from.is_ok() && taken.is_ok(), "{taken:?}");
    assert_eq!(began.elapsed(), Duration::ZERO);
    assert_eq!(vault.writes().len(), 1);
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
    let _ = std::fs::create_dir_all(kept::locks(&directory(&ctx)).join("configarr.lock"));

    assert!(resting(&ctx, None).await.is_err());
}

/// What a stop did not reach is named where the stop was of the whole stack or of that
/// service, and by nothing that stops neither.
#[tokio::test]
async fn a_run_that_goes_on_is_named_by_the_stop_that_was_to_stop_its_service() {
    let scratch = Scratch::new("goes-on");
    let (mut ctx, _) = holding(&scratch, "@daily", true, spoke(""));
    ctx.seams.engine = engine(Lifecycle::Exited, &["configarr"]);
    let one = |service: &str| vec![service.to_owned()];
    let form = one("automation");

    for (forms, action, addressed, named) in [
        (vec![], Action::Down, vec![], true),
        (vec![], Action::Stop(vec![]), vec![], true),
        (form.clone(), Action::Down, one("configarr"), true),
        (form, Action::Down, one("jellyfin"), false),
        (
            vec![],
            Action::Stop(one("configarr")),
            one("configarr"),
            true,
        ),
        (
            vec![],
            Action::Stop(one("jellyfin")),
            one("jellyfin"),
            false,
        ),
        (vec![], Action::Up, one("configarr"), false),
    ] {
        let going = still_going(&ctx, &forms, &action, &addressed).await;
        let stops: Vec<&str> = going.iter().map(|run| run.stop.as_str()).collect();
        let expected: &[&str] = if named {
            &["docker stop id-configarr"]
        } else {
            &[]
        };
        assert_eq!(stops, expected, "{action:?} of {forms:?}");
    }
}

/// A run whose container has ended is named by no stop.
#[tokio::test]
async fn a_run_that_has_ended_is_named_by_no_stop() {
    let scratch = Scratch::new("ended");
    let (mut ctx, _) = holding(&scratch, "@daily", true, spoke(""));
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["configarr"], Lifecycle::Exited, Health::None).running_once(),
    );

    let going = still_going(&ctx, &[], &Action::Down, &[]).await;

    assert!(going.is_empty(), "{going:?}");
}
