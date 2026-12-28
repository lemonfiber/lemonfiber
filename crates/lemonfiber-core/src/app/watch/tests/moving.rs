use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;

use super::{nothing_running, rereading, watching};
use crate::app::watch::asking::Asking;
use crate::app::watch::{supervise, Guarded, Guarding, Look};
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::filesystem::{Presence, Volume};
use crate::test_support::{spoke, Reporting};

/// The drives of a move, each answering its looks in turn and its last one for good.
struct Drives {
    before: (Vec<Presence>, AtomicUsize),
    after: (Vec<Presence>, AtomicUsize),
}

impl Drives {
    fn of(before: &[Presence], after: &[Presence]) -> Self {
        Self {
            before: (before.to_vec(), AtomicUsize::new(0)),
            after: (after.to_vec(), AtomicUsize::new(0)),
        }
    }
}

#[async_trait]
impl Volume for Drives {
    async fn presence(&self, path: &Path) -> Presence {
        let (readings, looked) = if path == Path::new("/moved") {
            &self.after
        } else {
            &self.before
        };
        let at = looked.fetch_add(1, Ordering::SeqCst);
        let read = readings.get(at).or(readings.last()).copied();
        read.unwrap_or(Presence::Gone)
    }
}

/// The reason a watch over `/data` ended, where the settings name `named` from its first wake
/// on and a container runs over `mounted`.
async fn ended(name: &str, named: &str, mounted: &str, drives: &Drives) -> Option<String> {
    let mut ctx = watching(Ok(spoke("")), Some("/data"));
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["sonarr"], Lifecycle::Running, Health::Healthy)
            .mounting(&[(mounted, "/data")]),
    );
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
    let drives = Drives::of(&[on, on, on, Presence::Gone], &[Presence::On(4)]);
    let reason = ended("watch-from", "DATA_ROOT=/moved\n", "/data", &drives).await;
    assert!(reason.is_some_and(|why| why.contains("no longer present")));

    let drives = Drives::of(&[on], &[Presence::On(4), Presence::On(4), Presence::Gone]);
    let reason = ended("watch-to", "DATA_ROOT=/moved\n", "/data", &drives).await;
    assert!(reason.is_some_and(|why| why.contains("no longer present")));
}

/// A location nothing runs over any more is let go of once another has taken its place.
#[tokio::test]
async fn a_location_nothing_runs_over_is_let_go_of() {
    let drives = Drives::of(
        &[Presence::On(9), Presence::On(9), Presence::On(5)],
        &[Presence::On(4), Presence::On(4), Presence::Gone],
    );
    let reason = ended("watch-left", "DATA_ROOT=/moved\n", "/moved", &drives).await;
    assert!(reason.is_some_and(|why| why.contains("no longer present")));
}

/// Settings that name no location on this machine leave the one guarded so far.
#[tokio::test]
async fn settings_that_name_no_location_leave_the_one_guarded() {
    let on = Presence::On(9);
    let drives = Drives::of(&[on, on, on, Presence::Gone], &[]);
    let reason = ended("watch-none", "", "/data", &drives).await;
    assert!(reason.is_some_and(|why| why.contains("no longer present")));
}

/// A location the containers left since the last wake is no loss once its drive goes.
#[tokio::test]
async fn a_location_left_since_the_last_wake_is_no_loss() {
    let mut ctx = watching(Ok(spoke("")), Some("/moved"));
    ctx.seams.engine = Arc::new(nothing_running());
    let drives = Drives::of(&[Presence::Gone], &[Presence::On(4)]);
    let mut guarding = Guarding {
        drives: &drives,
        guarded: vec![
            Guarded::new("/data".into(), 9),
            Guarded::new("/moved".into(), 4),
        ],
        coming: Asking::new(),
    };

    assert!(matches!(guarding.look(&ctx).await, Look::Holding));
    assert!(!guarding.guards(Some(Path::new("/data"))));
    assert!(guarding.guards(Some(Path::new("/moved"))));
}

/// A drive that answers its first look at once and its next only after a while, as gone.
struct Slow(AtomicUsize);

#[async_trait]
impl Volume for Slow {
    async fn presence(&self, _path: &Path) -> Presence {
        if self.0.fetch_add(1, Ordering::SeqCst) == 0 {
            return Presence::On(9);
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
        Presence::Gone
    }
}

/// A drive that does not answer is neither lost nor asked again, and what it answers in the
/// end is acted on.
#[tokio::test(start_paused = true)]
async fn a_drive_that_does_not_answer_is_not_lost_until_it_says_so() {
    let ctx = watching(Ok(spoke("")), Some("/data"));
    let drive = Slow(AtomicUsize::new(0));
    let forms = ["library".to_owned()];
    let began = tokio::time::Instant::now();

    let report = supervise(&ctx, &drive, &forms, Duration::from_secs(5)).await;

    assert!(report.is_ok_and(|one| one.reason.contains("no longer present")));
    assert!(began.elapsed() >= Duration::from_secs(60));
    assert_eq!(drive.0.load(Ordering::SeqCst), 2);
}
