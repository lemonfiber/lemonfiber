use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use super::watching;
use crate::app::watch::{supervise, SILENT, SILENT_BEFORE};
use crate::app::Ctx;
use crate::doctor::waking::WakingCheck;
use crate::doctor::{Check, Verdict};
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::filesystem::Presence;
use crate::ports::hosting::{Manager, Standing};
use crate::ports::Host;
use crate::test_support::{spoke, woke, Holds as _, Reporting};
use lemonfiber_fixtures::hosting::Hosting;
use lemonfiber_fixtures::machine::Woken;
use lemonfiber_fixtures::mounted::Drive;
use lemonfiber_fixtures::ports::Following;
use lemonfiber_fixtures::scratch::Scratch;

/// A machine that is set up and has the guard installed, whose clock follows the runtime's.
fn guarded(named: &str, data_root: &str) -> Ctx {
    let scratch = Scratch::new(named);
    assert!(std::fs::write(scratch.join(".env"), "").is_ok());
    let held = Hosting::installed("watch", Standing::Running);
    let mut ctx = watching(Ok(spoke("")), Some(data_root))
        .with_hosting(Hosting::holding(Manager::Systemd, "watch", held) as Arc<dyn Host>)
        .with_started(Arc::new(Woken {
            at: Some(1),
            awake: None,
            away: Ok(0),
        }));
    ctx.seams.clock = Following::started();
    ctx.settings.env_file = Some(scratch.join(".env"));
    ctx.holding(scratch)
}

/// Guard over `drive` for `long`, which it does not end within.
async fn guarding(ctx: &Ctx, drive: &Drive, long: Duration) {
    let forms = ["library".to_owned()];
    let guarding = supervise(ctx, drive, &forms, Duration::from_secs(5));
    let ended = tokio::time::timeout(long, guarding).await;
    assert!(ended.is_err(), "the guard goes on");
}

/// A drive that stops answering is no loss, and the doctor warns that the guard no longer does
/// its work, with which drive it is, which nothing kept beside the settings says.
#[tokio::test(start_paused = true)]
async fn a_drive_that_stops_answering_is_warned_about_with_which_it_is() {
    let ctx = guarded("guard-silent", "/media/films");
    let drive = Drive::settling(vec![Presence::On(9)]).slowing(Duration::from_secs(86_400));

    guarding(&ctx, &drive, Duration::from_secs(720)).await;

    assert_eq!(woke(&ctx, "guard"), (false, Some(SILENT.to_owned())));
    warned_of_the_drive(&ctx).await;
}

/// A guard that starts over a drive that does not answer guards nothing yet: the doctor warns of
/// that, with which drive it is, and it begins once the drive answers.
#[tokio::test(start_paused = true)]
async fn a_guard_over_a_drive_silent_from_the_start_is_warned_about_and_begins_later() {
    let ctx = guarded("guard-silent-start", "/media/films");
    let readings = || vec![Presence::On(9), Presence::On(9)];
    let never = Drive::playing(readings()).starting(Duration::from_secs(86_400));

    guarding(&ctx, &never, Duration::from_secs(720)).await;

    assert_eq!(woke(&ctx, "guard"), (false, Some(SILENT.to_owned())));
    warned_of_the_drive(&ctx).await;

    let late = Drive::playing(readings()).starting(Duration::from_secs(60));
    let forms = ["library".to_owned()];
    let report = supervise(&ctx, &late, &forms, Duration::from_secs(5)).await;
    assert!(report.is_ok_and(|report| report.reason.contains("no longer present")));
}

/// A rehearsal over such a drive waits for its answer and keeps nothing of the wait.
#[tokio::test(start_paused = true)]
async fn a_rehearsal_over_a_silent_drive_keeps_nothing() {
    let mut ctx = guarded("guard-silent-rehearsed", "/media/films");
    ctx.dry_run = true;
    let late = Drive::settling(vec![Presence::On(9)]).starting(Duration::from_secs(60));
    let forms = ["library".to_owned()];

    let report = supervise(&ctx, &late, &forms, Duration::from_secs(5)).await;

    assert!(report.is_ok_and(|report| report.would.is_some()));
    assert_eq!(woke(&ctx, "guard"), (false, None));
}

/// Hold the doctor to warning that the guard does not do its work, naming the drive.
async fn warned_of_the_drive(ctx: &Ctx) {
    let found = WakingCheck::new(ctx.clone()).run().await;
    let warned: Vec<_> = found
        .iter()
        .filter_map(|finding| match &finding.verdict {
            Verdict::Warn(problem) => Some(problem),
            _ => None,
        })
        .collect();
    assert!(
        matches!(warned.as_slice(), [one] if one.code.as_str() == "HOST-9"
            && one.detail.as_deref().is_some_and(|why| why.starts_with(SILENT)
                && why.contains("/media/films"))),
        "{found:?}"
    );
}

/// One guarded from before a move, while something still runs over it, is said to be that.
#[tokio::test(start_paused = true)]
async fn a_silent_drive_from_before_a_move_is_said_to_be_that_one() {
    let mut ctx = guarded("guard-silent-before", "/data");
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["sonarr"], Lifecycle::Running, Health::Healthy)
            .mounting(&[("/data", "/data")]),
    );
    let (_held, ctx) = super::rereading(ctx, "guard-silent-moved", |env| {
        assert!(std::fs::write(env, "DATA_ROOT=/moved\n").is_ok());
    });
    let on = Presence::On(4);
    let drive = Drive::settling(vec![Presence::On(9)])
        .slowing(Duration::from_secs(6))
        .beside(Path::new("/moved"), Drive::settling(vec![on]));

    guarding(&ctx, &drive, Duration::from_secs(120)).await;

    assert_eq!(woke(&ctx, "guard").1, Some(SILENT_BEFORE.to_owned()));
}
