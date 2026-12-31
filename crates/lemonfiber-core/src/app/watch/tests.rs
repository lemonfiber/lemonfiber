use std::sync::Arc;
use std::time::Duration;

use super::{assess, supervise, Availability, Loss, ALREADY_GONE, NOTHING_TO_WATCH};
use crate::app::Ctx;
use crate::config::paths::Paths;
use crate::config::{Protocols, Settings, Surroundings, DATA_ROOT_KEY};
use crate::error::Problem;
use crate::model::SupervisionReport;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::filesystem::Presence;
use crate::ports::process::{Failure, Output};
use crate::test_support::{a_context, spoke, Reporting, Scripted};
use lemonfiber_fixtures::mounted::Drive;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::Recording;

/// A context whose runner answers the stop with `result`, watching the given
/// data location.
fn watching(result: Result<Output, Failure>, data_root: Option<&str>) -> Ctx {
    let settings = Settings {
        protocols: Protocols::both(),
        data_root: data_root.map(std::path::PathBuf::from),
        ..Settings::default()
    };
    a_context()
        .runner(Arc::new(Scripted(result)))
        .engine(Arc::new(Reporting::default()))
        .settings(settings)
        .build()
}

async fn watch(ctx: &Ctx, drive: Drive) -> Result<SupervisionReport, Box<Problem>> {
    supervise(
        ctx,
        &drive,
        &["library".to_owned()],
        std::time::Duration::ZERO,
    )
    .await
}

#[test]
fn a_reading_is_judged_against_the_volume_the_watch_started_on() {
    assert!(matches!(
        assess(9, Presence::Gone),
        Availability::Lost(Loss::Vanished)
    ));
    assert!(matches!(assess(9, Presence::On(9)), Availability::Holding));
    assert!(matches!(
        assess(9, Presence::On(4)),
        Availability::Lost(Loss::Moved)
    ));
    // A reading that could not be taken is held, not treated as a loss.
    assert!(matches!(
        assess(9, Presence::Unknown),
        Availability::Holding
    ));
}

#[tokio::test]
async fn a_watch_with_no_data_location_says_there_is_nothing_to_watch() {
    let ctx = watching(Ok(spoke("")), None);
    let refused = watch(&ctx, Drive::playing(vec![])).await.err();
    assert_eq!(refused.map(|problem| problem.code), Some(NOTHING_TO_WATCH));
}

#[tokio::test(start_paused = true)]
async fn a_location_gone_or_unsaid_when_the_watch_begins_is_waited_for() {
    for found in [Presence::Gone, Presence::Unknown] {
        let mut ctx = watching(Ok(spoke("")), Some("/data"));
        let empty = Reporting::holding(&[], Lifecycle::Running, Health::Healthy);
        ctx.seams.engine = Arc::new(empty);
        let waiting = watch(&ctx, Drive::settling(vec![found]));
        let ended = tokio::time::timeout(Duration::from_secs(3_600), waiting).await;
        assert!(ended.is_err(), "{found:?}");
    }
}

/// Where the engine runs on another machine, a drive that is missing on this one is no loss.
#[tokio::test(start_paused = true)]
async fn a_drive_missing_here_says_nothing_of_an_engine_elsewhere() {
    use crate::ports::docker::{Origin, Target};
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = watching(Ok(spoke("")), Some("/data"));
    ctx.settings.docker = Target::at("tcp://192.168.1.9:2376", Origin::Variable);
    ctx.seams.runner = runner.clone();
    let (gone, forms) = (
        Drive::settling(vec![Presence::Gone]),
        ["library".to_owned()],
    );
    let waiting = supervise(&ctx, &gone, &forms, Duration::from_secs(5));
    let ended = tokio::time::timeout(Duration::from_secs(600), waiting).await;
    assert!(ended.is_err(), "the guard goes on");
    let stopped = |argv: &Vec<String>| argv.iter().any(|word| word == "stop");
    assert!(!runner.seen().iter().any(stopped), "{:?}", runner.seen());
}

#[tokio::test]
async fn a_data_root_that_vanishes_stops_the_services() {
    let ctx = watching(Ok(spoke("")), Some("/data"));
    let report = watch(&ctx, Drive::playing(vec![Presence::On(9), Presence::Gone]))
        .await
        .ok();
    assert_eq!(
        report.map(|report| (report.stopped, report.reason.contains("no longer present"))),
        Some((true, true))
    );
}

#[tokio::test]
async fn a_data_root_that_holds_before_it_is_lost_keeps_checking() {
    let ctx = watching(Ok(spoke("")), Some("/data"));
    let report = watch(
        &ctx,
        Drive::playing(vec![Presence::On(9), Presence::On(9), Presence::Gone]),
    )
    .await
    .ok();
    assert_eq!(report.map(|report| report.stopped), Some(true));
}

#[tokio::test(start_paused = true)]
async fn a_watch_asked_for_as_a_command_guards_the_volume_the_context_names() {
    // The whole of what a surface has to supply: which drive to ask about is
    // the context's, and how often to ask is this command's own — a surface
    // that could choose the interval could choose one that misses the moment
    // the watch exists for.
    let ctx = watching(Ok(spoke("")), Some("/data")).with_volume(Arc::new(Drive::playing(vec![
        Presence::On(9),
        Presence::Gone,
    ])));
    let outcome = crate::app::dispatch(
        crate::app::Command::Watch {
            forms: vec!["library".to_owned()],
        },
        &ctx,
    )
    .await;

    // The same report `supervise` comes to when it is asked directly, so
    // dispatching changes only which drive it asks and how often.
    let directly = watch(
        &watching(Ok(spoke("")), Some("/data")),
        Drive::playing(vec![Presence::On(9), Presence::Gone]),
    )
    .await;
    assert_eq!(outcome.ok(), directly.ok().map(crate::app::Outcome::Watch));
}

#[tokio::test]
async fn a_watch_asked_for_with_nothing_to_guard_is_refused_as_a_command_too() {
    let ctx = watching(Ok(spoke("")), None);
    let refused = crate::app::dispatch(
        crate::app::Command::Watch {
            forms: vec!["library".to_owned()],
        },
        &ctx,
    )
    .await
    .err();
    assert_eq!(refused.map(|problem| problem.code), Some(NOTHING_TO_WATCH));
}

#[tokio::test]
async fn a_reading_that_cannot_be_taken_is_held_not_acted_on() {
    // A transient error mid-watch — the drive is still there. The watch holds
    // through it and only stops when the volume genuinely goes.
    let ctx = watching(Ok(spoke("")), Some("/data"));
    let report = watch(
        &ctx,
        Drive::playing(vec![Presence::On(9), Presence::Unknown, Presence::Gone]),
    )
    .await
    .ok();
    assert_eq!(
        report.map(|report| (report.stopped, report.reason.contains("no longer present"))),
        Some((true, true)),
        "the hiccup was held; the real loss stopped the services"
    );
}

#[tokio::test]
async fn a_rehearsed_watch_says_what_it_would_guard_and_never_takes_a_second_look() {
    // The one command where stopping short of the last step would mean not
    // stopping at all: a watch is a wait, so a rehearsal that ran it would hold
    // until somebody unplugged the drive.
    let ctx = watching(Ok(spoke("")), Some("/data")).rehearsing();
    let drive = Drive::playing(vec![Presence::On(9), Presence::Gone]);
    let report = supervise(
        &ctx,
        &drive,
        &["library".to_owned()],
        std::time::Duration::from_secs(5),
    )
    .await
    .ok();

    assert_eq!(drive.looked(), 1, "it looked twice, which is watching");
    let would = report.and_then(|report| report.would);
    assert_eq!(
        would
            .as_ref()
            .map(|would| (would.root.clone(), would.every)),
        Some(("/data".to_owned(), 5))
    );
    assert!(
        would.is_some_and(|would| would.command.iter().any(|word| word == "stop")),
        "a rehearsal that printed no invocation, or one that was not the stop, \
         printed nothing worth reading"
    );
}

#[tokio::test]
async fn a_rehearsed_watch_over_a_location_this_machine_says_nothing_of_is_refused() {
    let ctx = watching(Ok(spoke("")), Some("/data")).rehearsing();
    let unsaid = Drive::settling(vec![Presence::Unknown]);
    let refused = watch(&ctx, unsaid).await.err();
    assert_eq!(refused.map(|problem| problem.code), Some(ALREADY_GONE));
}

#[tokio::test]
async fn a_rehearsed_watch_with_nothing_to_guard_is_refused_the_way_a_real_one_is() {
    // The gates are facts about the machine rather than consequences of acting, so
    // a rehearsal meets them where a real watch meets them.
    let ctx = watching(Ok(spoke("")), None).rehearsing();
    let refused = watch(&ctx, Drive::playing(vec![])).await.err();
    assert_eq!(refused.map(|problem| problem.code), Some(NOTHING_TO_WATCH));
}

#[tokio::test]
async fn a_data_root_that_becomes_a_different_volume_is_a_loss() {
    let ctx = watching(Ok(spoke("")), Some("/data"));
    let report = watch(&ctx, Drive::playing(vec![Presence::On(9), Presence::On(4)]))
        .await
        .ok();
    assert_eq!(
        report.map(|report| report.reason.contains("different volume")),
        Some(true)
    );
}

#[tokio::test]
async fn services_that_cannot_be_stopped_are_reported_not_hidden() {
    let ctx = watching(
        Err(Failure::NotFound {
            program: "docker".to_owned(),
        }),
        Some("/data"),
    );
    let report = watch(&ctx, Drive::playing(vec![Presence::On(9), Presence::Gone]))
        .await
        .ok();
    assert_eq!(report.map(|report| report.stopped), Some(false));
}

/// The guard keeps a wake where this machine says the drive is there, and why it came to
/// nothing where it says nothing.
#[tokio::test]
async fn a_guard_keeps_whether_it_could_ask_after_the_drive() {
    for (named, seen, came_to) in [
        ("guard-wakes", Presence::On(9), (true, None)),
        (
            "guard-unasked",
            Presence::Unknown,
            (false, Some(super::UNASKED.to_owned())),
        ),
    ] {
        let held = Scratch::new(named);
        assert!(std::fs::write(held.join(".env"), "").is_ok());
        let mut ctx = watching(Ok(spoke("")), Some("/data"));
        ctx.settings.env_file = Some(held.join(".env"));
        let drive = Drive::playing(vec![Presence::On(9), seen, Presence::Gone]);
        assert!(watch(&ctx, drive).await.is_ok());
        assert_eq!(crate::test_support::woke(&ctx, "guard"), came_to, "{named}");
    }
}

mod absent;
mod forwarding;
mod losing;
mod moving;
mod silent;
#[cfg(unix)]
mod starting;

/// An engine that answers, over a machine that runs nothing.
fn nothing_running() -> Reporting {
    Reporting::holding(&[], Lifecycle::Running, Health::Healthy)
}

/// One over a machine that runs a service of the library, over no location.
fn a_service_running() -> Reporting {
    Reporting::holding(&["jellyfin"], Lifecycle::Running, Health::Healthy)
}

/// One over a machine that runs a service of the library over `/data`.
fn over_the_location() -> Reporting {
    a_service_running().mounting(&[("/data", "/data")])
}

/// A watch over `/data` on a machine that runs a service.
fn over_a_service() -> Ctx {
    let mut ctx = watching(Ok(spoke("")), Some("/data"));
    ctx.seams.engine = Arc::new(a_service_running());
    ctx
}

/// `ctx` reading its settings again from beneath `named`, where the environment file is
/// made by `file`.
fn rereading(ctx: Ctx, named: &str, file: impl FnOnce(&std::path::Path)) -> (Scratch, Ctx) {
    let held = Scratch::named(named);
    let paths = Paths::rooted(&held.join("config"), &held.join("data"));
    assert!(std::fs::create_dir_all(paths.config_dir()).is_ok());
    file(&paths.env_file());
    let ctx = ctx.surrounded_by(Surroundings {
        paths: Some(paths),
        ..Surroundings::default()
    });
    (held, ctx)
}

/// A watch told no form guards the ones last started, read again as it goes.
#[tokio::test]
async fn a_watch_told_no_form_guards_the_ones_last_started() {
    let (_held, ctx) = rereading(over_a_service(), "watch-following", |env| {
        assert!(std::fs::write(env, format!("{DATA_ROOT_KEY}=/data\n")).is_ok());
        let started = env.with_file_name(crate::config::paths::AUTOSTART);
        assert!(std::fs::write(started, r#"{"last_run":["library"]}"#).is_ok());
    });
    let drive = Drive::playing(vec![Presence::On(9), Presence::On(9), Presence::Gone]);

    let report = supervise(&ctx, &drive, &[], std::time::Duration::ZERO).await;

    assert_eq!(
        report.ok().map(|report| report.forms),
        Some(vec!["library".to_owned()])
    );
}

/// A data location moved while the watch runs is the one it guards from then on, once it is
/// there; until then the one before is.
#[tokio::test]
async fn a_data_location_moved_while_it_runs_is_the_one_a_watch_guards() {
    for (found, why) in [
        (Presence::On(4), "no longer present"),
        (Presence::Gone, "a different volume"),
    ] {
        let (_held, ctx) = rereading(over_a_service(), "watch-moved", |env| {
            assert!(std::fs::write(env, format!("{DATA_ROOT_KEY}=/moved\n")).is_ok());
        });
        let readings = vec![
            Presence::On(9),
            Presence::On(9),
            found,
            Presence::On(4),
            Presence::Gone,
        ];
        let report = watch(&ctx, Drive::playing(readings)).await.ok();
        assert!(
            report.as_ref().is_some_and(|one| one.reason.contains(why)),
            "{report:?}"
        );
    }
}

/// Settings that cannot be read stop neither the guarding nor the stop it ends in.
#[tokio::test]
async fn a_watch_whose_settings_cannot_be_read_goes_on_guarding() {
    let (_held, ctx) = rereading(over_a_service(), "watch-unread", |env| {
        assert!(std::fs::create_dir_all(env).is_ok());
    });
    let readings = vec![Presence::On(9), Presence::On(9), Presence::Gone];
    let report = watch(&ctx, Drive::playing(readings)).await.ok();
    assert_eq!(
        report.map(|one| (one.stopped, one.reason.contains("no longer present"))),
        Some((true, true))
    );
}
