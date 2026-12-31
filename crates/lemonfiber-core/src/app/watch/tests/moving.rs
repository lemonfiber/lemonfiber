use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use super::{nothing_running, rereading, watching};
use crate::app::watch::asking::Asking;
use crate::app::watch::{supervise, Guarded, Guarding, Look};
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::filesystem::Presence;
use crate::test_support::{spoke, Reporting};
use lemonfiber_fixtures::mounted::Drive;

/// The drives of a move, each answering its looks in turn and its last one for good.
fn moving(before: &[Presence], after: &[Presence]) -> Drive {
    let after = Drive::settling(after.to_vec());
    Drive::settling(before.to_vec()).beside(Path::new("/moved"), after)
}

/// The reason a watch over `/data` ended, where the settings name `named` from its first wake
/// on and a container of the library runs over `mounted`.
async fn ended(name: &str, named: &str, mounted: &str, drives: &Drive) -> Option<String> {
    ended_over(name, named, over(mounted, Lifecycle::Running), drives).await
}

/// An engine with a container of the library over `mounted` in `lifecycle`.
fn over(mounted: &str, lifecycle: Lifecycle) -> Reporting {
    Reporting::holding(&["jellyfin"], lifecycle, Health::Healthy).mounting(&[(mounted, "/data")])
}

/// The same as [`ended`], over the containers of `engine`.
async fn ended_over(name: &str, named: &str, engine: Reporting, drives: &Drive) -> Option<String> {
    let mut ctx = watching(Ok(spoke("")), Some("/data"));
    ctx.seams.engine = Arc::new(engine);
    let (_held, ctx) = rereading(ctx, name, |env| {
        assert!(std::fs::write(env, named).is_ok());
    });
    let forms = ["library".to_owned()];
    let guarding = supervise(&ctx, drives, &forms, Duration::ZERO);
    let report = tokio::time::timeout(Duration::from_secs(30), guarding).await;
    report.ok()?.ok().map(|report| report.reason)
}

/// A move leaves the location before it guarded for as long as a container still runs over it,
/// beside the one the settings name.
#[tokio::test]
async fn a_location_moved_from_is_guarded_while_a_container_runs_over_it() {
    let on = Presence::On(9);
    let drives = moving(&[on, on, on, Presence::Gone], &[Presence::On(4)]);
    let reason = ended("watch-from", "DATA_ROOT=/moved\n", "/data", &drives).await;
    assert!(reason.is_some_and(|why| why.contains("no longer present")));

    let drives = moving(&[on], &[Presence::On(4), Presence::On(4), Presence::Gone]);
    let reason = ended("watch-to", "DATA_ROOT=/moved\n", "/data", &drives).await;
    assert!(reason.is_some_and(|why| why.contains("no longer present")));
}

/// A location nothing runs over any more is let go of once another has taken its place.
#[tokio::test]
async fn a_location_nothing_runs_over_is_let_go_of() {
    let drives = moving(
        &[Presence::On(9), Presence::On(9), Presence::On(5)],
        &[Presence::On(4), Presence::On(4), Presence::Gone],
    );
    let reason = ended("watch-left", "DATA_ROOT=/moved\n", "/moved", &drives).await;
    assert!(reason.is_some_and(|why| why.contains("no longer present")));
}

/// A container on Docker Desktop mounts a drive of this machine beneath the engine's own
/// name for it, and holds the watch on that drive all the same.
#[tokio::test]
async fn a_location_a_desktop_engine_names_its_own_way_is_guarded_too() {
    for desktop in ["/host_mnt/data", "/run/desktop/mnt/host/data"] {
        let on = Presence::On(9);
        let drives = moving(&[on, on, on, Presence::Gone], &[Presence::On(4)]);
        let reason = ended("watch-desktop", "DATA_ROOT=/moved\n", desktop, &drives).await;
        assert!(
            reason.is_some_and(|why| why.contains("no longer present")),
            "{desktop}"
        );
    }
}

/// A lettered drive is known by the name Docker Desktop has for it beneath its own mount of
/// this machine, and no other drive or directory is.
#[tokio::test]
async fn a_lettered_drive_is_known_by_the_name_a_desktop_engine_has_for_it() {
    for (mounted, on) in [
        ("/run/desktop/mnt/host/d/Media/library", true),
        ("/host_mnt/d/Media", true),
        ("/run/desktop/mnt/host/c/Media", false),
        ("/run/desktop/mnt/host/d/MediaElsewhere", false),
        ("/d/other", false),
    ] {
        let engine = Reporting::holding(&["sonarr"], Lifecycle::Running, Health::Healthy)
            .mounting(&[(mounted, "/data")]);
        let mut ctx = watching(Ok(spoke("")), Some("D:\\Media"));
        ctx.seams.engine = Arc::new(engine);
        assert_eq!(
            super::super::held::used(&ctx, Path::new("D:\\Media")).await,
            on,
            "{mounted}"
        );
    }
}

/// A container that stands still writes nothing, so one left over a location holds no watch
/// on it.
#[tokio::test]
async fn a_location_only_a_stopped_container_is_over_is_let_go_of() {
    let drives = moving(
        &[Presence::On(9), Presence::On(9), Presence::On(5)],
        &[Presence::On(4), Presence::On(4), Presence::Gone],
    );
    let still = over("/data", Lifecycle::Exited).alongside(over("/moved", Lifecycle::Running));
    let reason = ended_over("watch-still", "DATA_ROOT=/moved\n", still, &drives).await;
    assert!(reason.is_some_and(|why| why.contains("no longer present")));
}

/// Settings that name no location on this machine leave the one guarded so far.
#[tokio::test]
async fn settings_that_name_no_location_leave_the_one_guarded() {
    let on = Presence::On(9);
    let drives = moving(&[on, on, on, Presence::Gone], &[]);
    let reason = ended("watch-none", "", "/data", &drives).await;
    assert!(reason.is_some_and(|why| why.contains("no longer present")));
}

/// A location the containers left since the last wake is no loss once its drive goes.
#[tokio::test]
async fn a_location_left_since_the_last_wake_is_no_loss() {
    let mut ctx = watching(Ok(spoke("")), Some("/moved"));
    ctx.seams.engine = Arc::new(nothing_running());
    let drives = moving(&[Presence::Gone], &[Presence::On(4)]);
    let mut guarding = Guarding {
        drives: &drives,
        guarded: vec![
            Guarded::new("/data".into(), 9),
            Guarded::new("/moved".into(), 4),
        ],
        coming: Asking::new(),
    };

    assert!(matches!(guarding.look(&ctx, None).await, Look::Holding));
    assert!(!guarding.guards(Some(Path::new("/data"))));
    assert!(guarding.guards(Some(Path::new("/moved"))));
}

/// Which drive is silent is told apart: the one the settings name, or one from before a move.
#[tokio::test(start_paused = true)]
async fn a_silent_drive_is_the_one_the_settings_name_or_one_from_before() {
    let ctx = watching(Ok(spoke("")), Some("/moved"));
    let minute = Duration::from_secs(60);
    let looks = |wait: Duration| Drive::settling(vec![Presence::On(9)]).slowing(wait);
    for (before, now, named) in [(minute, Duration::ZERO, false), (minute, minute, true)] {
        let drives = looks(before).beside(Path::new("/moved"), looks(now));
        let mut guarding = Guarding {
            drives: &drives,
            guarded: vec![
                Guarded::new("/moved".into(), 9),
                Guarded::new("/data".into(), 9),
            ],
            coming: Asking::new(),
        };
        assert!(matches!(guarding.look(&ctx, None).await, Look::Holding));
        assert!(
            matches!(guarding.look(&ctx, None).await, Look::Silent { named: here } if here == named),
            "{named}"
        );
    }
}

/// A drive that does not answer is neither lost nor asked again, and what it answers in the
/// end is acted on.
#[tokio::test(start_paused = true)]
async fn a_drive_that_does_not_answer_is_not_lost_until_it_says_so() {
    let ctx = watching(Ok(spoke("")), Some("/data"));
    let drive = Drive::playing(vec![Presence::On(9)]).slowing(Duration::from_secs(60));
    let forms = ["library".to_owned()];
    let began = tokio::time::Instant::now();

    let report = supervise(&ctx, &drive, &forms, Duration::from_secs(5)).await;

    assert!(report.is_ok_and(|one| one.reason.contains("no longer present")));
    assert!(began.elapsed() >= Duration::from_secs(60));
    assert_eq!(drive.looked(), 2);
}

/// Nor is one whose services all run over the location that took its place.
#[tokio::test]
async fn a_location_whose_services_moved_on_is_no_loss() {
    let mut ctx = watching(Ok(spoke("")), Some("/moved"));
    ctx.seams.engine = Arc::new(over("/moved", Lifecycle::Running));
    let drives = moving(&[Presence::Gone], &[Presence::On(4)]);
    let mut guarding = Guarding {
        drives: &drives,
        guarded: vec![
            Guarded::new("/data".into(), 9),
            Guarded::new("/moved".into(), 4),
        ],
        coming: Asking::new(),
    };

    let services = Some(vec!["jellyfin".to_owned()]);
    assert!(matches!(guarding.look(&ctx, services).await, Look::Holding));
    assert!(!guarding.guards(Some(Path::new("/data"))));
    assert!(guarding.guards(Some(Path::new("/moved"))));
}
