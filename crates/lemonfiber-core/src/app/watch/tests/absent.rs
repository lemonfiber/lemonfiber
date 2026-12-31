//! A drive that goes while nothing runs over it.

use std::sync::Arc;
use std::time::Duration;

use super::{nothing_running, over_the_location, watching};
use crate::app::watch::supervise;
use crate::app::Ctx;
use crate::model::SupervisionReport;
use crate::ports::filesystem::Presence;
use crate::test_support::{spoke, Reporting};
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::mounted::Drive;
use lemonfiber_fixtures::support::Recording;

/// A watch over `/data` on a machine that runs nothing, and has a service of the library
/// running over it from the listing after the first `listings` on.
fn running_after(listings: usize) -> (Ctx, Arc<Recording>, Arc<Heard>) {
    let later = over_the_location().waking_after(listings);
    over(nothing_running().over(Arc::new(later)))
}

/// A watch over `/data` on `engine`, what it was told and what was said.
fn over(engine: Reporting) -> (Ctx, Arc<Recording>, Arc<Heard>) {
    let (runner, heard) = (
        Arc::new(Recording::answering(Ok(spoke("")))),
        Arc::new(Heard::default()),
    );
    let mut ctx = watching(Ok(spoke("")), Some("/data"));
    ctx.seams.engine = Arc::new(engine);
    ctx.seams.runner = runner.clone();
    (ctx.with_narrator(heard.clone()), runner, heard)
}

/// What a watch over `drive` ended with, where it did within an hour.
async fn guarding(ctx: &Ctx, drive: &Drive) -> Option<SupervisionReport> {
    let forms = ["library".to_owned()];
    let guarding = supervise(ctx, drive, &forms, Duration::from_secs(5));
    let ended = tokio::time::timeout(Duration::from_secs(3_600), guarding).await;
    ended.ok()?.ok()
}

/// A drive that is there as the watch begins and is then gone for `looks` looks before `then`.
fn gone_for(looks: usize, then: &[Presence]) -> Drive {
    let mut found = vec![Presence::On(9), Presence::On(9)];
    found.extend(vec![Presence::Gone; looks]);
    found.extend(then);
    Drive::settling(found)
}

fn stopped(runner: &Recording) -> bool {
    runner.seen().iter().flatten().any(|word| word == "stop")
}

/// The watch goes on, says once that it waits, and stops nothing.
#[tokio::test(start_paused = true)]
async fn a_drive_that_goes_while_nothing_runs_over_it_is_waited_for() {
    let (ctx, runner, heard) = over(nothing_running());

    assert!(guarding(&ctx, &gone_for(1, &[])).await.is_none());

    assert!(!stopped(&runner), "{:?}", runner.seen());
    let said = heard.said();
    assert!(
        matches!(said.as_slice(), [one] if one.starts_with("nothing runs over it: waiting for the data location /data")),
        "{said:?}"
    );
}

/// What is started over the folder that is left is stopped, which ends the watch.
#[tokio::test(start_paused = true)]
async fn what_starts_over_a_drive_that_is_waited_for_is_stopped() {
    let (ctx, runner, _heard) = running_after(20);

    let report = guarding(&ctx, &gone_for(1, &[])).await;

    assert!(
        report
            .as_ref()
            .is_some_and(|one| one.stopped && one.services == ["jellyfin"]),
        "{report:?}"
    );
    assert!(stopped(&runner));
}

/// A drive that is back is guarded on whatever volume it is on now, so what runs over it is left
/// alone, and one that goes again is a loss.
#[tokio::test(start_paused = true)]
async fn a_drive_that_is_back_is_guarded_as_it_is_now() {
    let (ctx, runner, _heard) = running_after(5);
    assert!(guarding(&ctx, &gone_for(3, &[Presence::On(4)]))
        .await
        .is_none());
    assert!(!stopped(&runner), "{:?}", runner.seen());

    let (ctx, _runner, _heard) = running_after(5);
    let again = gone_for(
        3,
        &[
            Presence::On(4),
            Presence::On(4),
            Presence::On(4),
            Presence::Gone,
        ],
    );
    let report = guarding(&ctx, &again).await;
    assert!(report.is_some_and(|one| one.services == ["jellyfin"]));
}

/// While it is waited for, neither an engine that stops answering nor a drive that does not say
/// ends the watch.
#[tokio::test(start_paused = true)]
async fn an_engine_or_a_drive_that_falls_silent_meanwhile_is_waited_for_too() {
    let (ctx, runner, _heard) = over(nothing_running().leaving_after(3));
    assert!(guarding(&ctx, &gone_for(1, &[])).await.is_none());
    assert!(!stopped(&runner), "{:?}", runner.seen());

    for unsaid in [
        vec![Presence::Unknown],
        vec![Presence::On(4), Presence::Unknown],
    ] {
        let (ctx, runner, _heard) = over(nothing_running());
        assert!(guarding(&ctx, &gone_for(1, &unsaid)).await.is_none());
        assert!(!stopped(&runner), "{:?}", runner.seen());
    }
}

/// A folder the drive left behind is not the drive: what starts over it is stopped.
#[tokio::test(start_paused = true)]
async fn a_folder_left_behind_does_not_count_as_the_drive_being_back() {
    use crate::app::engine::grounded::mounted;
    use lemonfiber_fixtures::mounted::Mounts;
    use lemonfiber_fixtures::scratch::Scratch;

    let mounts = Arc::new(Mounts::default()).mounted("/data", Presence::On(9));
    let (mut ctx, runner, _heard) = running_after(20);
    let dir = Scratch::new("watch-left-behind");
    ctx.settings.env_file = Some(dir.join(".env"));
    ctx.settings.stack_dir = Some(dir.join("stack"));
    let ctx = ctx.with_volume(mounts.clone());
    mounted::kept(&ctx).await;
    let leaving = Arc::clone(&mounts);
    let goes = async move {
        tokio::time::sleep(Duration::from_secs(12)).await;
        leaving.unmounted("/data");
        std::future::pending::<()>().await;
    };
    let forms = ["library".to_owned()];
    let watched = supervise(&ctx, mounts.as_ref(), &forms, Duration::from_secs(5));
    let report = tokio::select! {
        report = watched => report.ok(),
        () = goes => None,
        () = tokio::time::sleep(Duration::from_secs(3_600)) => None,
    };

    assert!(report.is_some_and(|one| one.services == ["jellyfin"]));
    assert!(stopped(&runner));
}

/// A guard that finds nothing running at the stop does not hold the next boot back; one that
/// stopped something does.
#[tokio::test(start_paused = true)]
async fn a_stop_that_finds_nothing_running_holds_no_boot_back() {
    use lemonfiber_fixtures::scratch::Scratch;

    for (engine, held_back) in [(nothing_running(), false), (over_the_location(), true)] {
        let (mut ctx, _runner, _heard) = over(engine);
        let dir = Scratch::new("watch-nothing-left");
        ctx.settings.env_file = Some(dir.join(".env"));
        let ctx = ctx.with_started(Arc::new(lemonfiber_fixtures::machine::Booted {
            at: Some(1_000),
            power: None,
        }));
        let forms = ["library".to_owned()];
        let mut held = crate::app::watch::held::Held::of(&ctx, &forms).await;

        let halt = held.stop(std::path::Path::new("/data")).await;

        assert_eq!(halt.services.is_empty(), !held_back);
        let boot = crate::app::boot::left_stopped(&ctx.clone().by_itself()).await;
        assert_eq!(boot.is_err(), held_back);
    }
}
