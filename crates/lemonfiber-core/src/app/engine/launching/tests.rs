use std::path::PathBuf;
use std::sync::Arc;

use super::{judged, Launch, Launched, Standing, START};
use crate::app::engine::grounded::{self, once};
use crate::app::engine::Containers;
use crate::app::Ctx;
use crate::config::Settings;
use crate::error::codes::life::NO_DATA_LOCATION;
use crate::error::Problem;
use crate::journal::Kind;
use crate::ports::docker::{ExecOutput, Health, Lifecycle, Origin, Target};
use crate::ports::filesystem::{Presence, Volume};
use crate::ports::process::{Failure, Output};
use crate::test_support::{
    a_context, a_placed, an_installed, refused, spoke, Holds as _, Reporting,
};
use lemonfiber_fixtures::mounted::{Drive, Mounts};
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::Recording;

const LIBRARY: &str = "/Volumes/Media/library";
const DRIVE: &str = "/Volumes/Media";

/// The start every test here runs.
fn up() -> Vec<String> {
    ["docker", "compose", "up"].map(str::to_owned).to_vec()
}

fn named(services: &[&str]) -> Vec<String> {
    services.iter().map(|one| (*one).to_owned()).collect()
}

/// An engine running `jellyfin` over the library.
fn running() -> Reporting {
    Reporting::holding(&["jellyfin"], Lifecycle::Running, Health::Healthy)
        .mounting(&[(LIBRARY, "/data"), ("/srv/config", "/config")])
}

/// A machine with its library at [`LIBRARY`], over `volume`.
fn machine(name: &str, volume: Arc<dyn Volume>, runner: &Arc<Recording>, engine: Reporting) -> Ctx {
    let dir = Scratch::new(name);
    assert!(std::fs::write(dir.join(".env"), "").is_ok());
    a_context()
        .runner(Arc::clone(runner) as Arc<dyn crate::ports::Runner>)
        .engine(Arc::new(engine))
        .settings(Settings {
            env_file: Some(dir.join(".env")),
            stack_dir: Some(dir.join("stack")),
            data_root: Some(PathBuf::from(LIBRARY)),
            ..Settings::default()
        })
        .build()
        .with_volume(volume)
        .holding(dir)
}

/// A drive holding the library, which goes and leaves its folder once a call carrying `word`
/// runs.
fn going_at(word: &str) -> (Arc<Mounts>, Arc<Recording>) {
    let mounts = Arc::new(Mounts::default()).mounted(DRIVE, Presence::On(9));
    let goes = Arc::clone(&mounts);
    let runner = Recording::answering(Ok(spoke(""))).on(word, move || goes.unmounted(DRIVE));
    (mounts, Arc::new(runner))
}

/// Each `docker` call `runner` was handed but the start itself.
fn told(runner: &Recording) -> Vec<String> {
    let calls = runner.seen().into_iter().map(|argv| argv.join(" "));
    calls.filter(|argv| !argv.contains("compose")).collect()
}

/// Each way a start is run, and what is said of the drive that went where it did.
async fn every_way(ctx: &Ctx, way: usize) -> Result<Option<Box<Problem>>, Box<Problem>> {
    let services = named(&["jellyfin"]);
    let launch = Launch::of(ctx, &services);
    match way {
        0 => Ok(launch.run(&up()).await?.lost),
        1 => Ok(launch.tried(&up()).await?.lost),
        2 => Ok(launch.told(&up()).await?.lost),
        _ => {
            let (mut progress, footing) = launch.streamed(&up()).await?;
            while progress.recv().await.is_some() {}
            Ok(footing.gone(ctx, true).await)
        }
    }
}

/// However it is run, a start over a drive that is gone runs nothing.
#[tokio::test(start_paused = true)]
async fn every_way_a_start_is_run_asks_for_the_drive_right_before_it() {
    for way in 0..4 {
        let runner = Arc::new(Recording::answering(Ok(spoke(""))));
        let gone = Arc::new(Drive::settling(vec![Presence::Gone]));
        let ctx = machine("launch-away", gone, &runner, running());
        let refused = every_way(&ctx, way).await.err();
        assert_eq!(refused.map(|one| one.code), Some(NO_DATA_LOCATION), "{way}");
        assert!(runner.seen().is_empty(), "{way}");
    }
}

/// However it is run, a first start whose drive goes meanwhile has what it started stopped, and
/// keeps where the drive was, so the folder it left behind is never taken for it.
#[tokio::test(start_paused = true)]
async fn every_way_a_start_is_run_stops_what_it_started_over_a_drive_that_went() {
    for way in 0..4 {
        let (mounts, runner) = going_at("up");
        let ctx = machine("launch-went", mounts.clone(), &runner, running());

        let lost = every_way(&ctx, way).await.ok().flatten();

        let said = lost
            .as_ref()
            .map(|one| one.summary.clone())
            .unwrap_or_default();
        assert_eq!(lost.map(|one| one.code), Some(NO_DATA_LOCATION), "{way}");
        assert!(
            said.contains("went away while services were starting")
                && said.contains("Stopped: jellyfin"),
            "{way}: {said}"
        );
        let told = told(&runner);
        assert!(!told.is_empty() && told.iter().all(|one| one == "docker stop id-jellyfin"));
        assert!(once(&ctx).await.is_err(), "{way}: the folder is no drive");
        let _ = mounts.mounted(DRIVE, Presence::On(9));
        assert!(once(&ctx).await.is_ok(), "{way}: and the drive is");
    }
}

/// A drive that is back before the stop has what was started restarted, and the start went well.
#[tokio::test(start_paused = true)]
async fn a_drive_back_before_the_stop_has_what_was_started_restarted() {
    let (there, gone) = (Presence::On(9), Presence::Gone);
    let drive = Drive::settling(vec![there, there, there, there, there, gone, gone, there]);
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = machine("launch-back", Arc::new(drive), &runner, running());

    let lost = every_way(&ctx, 0).await;

    assert!(matches!(lost, Ok(None)), "{lost:?}");
    assert_eq!(told(&runner), ["docker restart id-jellyfin"]);
}

/// A start judged for what it first started says the loss beside what the command came to, and
/// in place of why it could not be run to the end.
#[tokio::test(start_paused = true)]
async fn a_loss_is_said_whether_or_not_the_command_could_be_run() {
    let absent = Failure::NotFound {
        program: "docker".to_owned(),
    };
    for (answer, ran) in [(Ok(spoke("")), true), (Err(absent), false)] {
        let mounts = Arc::new(Mounts::default()).mounted(DRIVE, Presence::On(9));
        let goes = Arc::clone(&mounts);
        let runner = Recording::answering(answer).on("up", move || goes.unmounted(DRIVE));
        let ctx = machine("launch-judged", mounts, &Arc::new(runner), running());
        let services = named(&["jellyfin"]);
        let before = Containers::read(&ctx).await;

        let came_to = judged(&ctx, (&up(), false), (&before, &services)).await;

        assert_eq!(came_to.is_ok(), ran);
        let lost = came_to.map_or_else(Some, |(_, lost)| lost);
        assert!(lost.is_some_and(|one| one.summary.contains("went away while")));
    }
}

/// An engine that does not say what runs leaves the loss said, with nothing named as stopped.
#[tokio::test(start_paused = true)]
async fn a_drive_that_went_is_said_where_the_engine_does_not_answer() {
    let (mounts, runner) = going_at("up");
    let ctx = machine("launch-silent", mounts, &runner, Reporting::absent());
    let lost = every_way(&ctx, 0).await.ok().flatten();
    assert!(lost.is_some_and(|one| !one.summary.contains("Stopped")));
    assert!(told(&runner).is_empty());
}

/// Nobody but the start at boot is named the command that starts the stack again: it knows the
/// forms, and somebody at a keyboard knows what they typed.
#[tokio::test(start_paused = true)]
async fn a_start_nobody_asked_for_names_the_command_that_starts_it_again() {
    for by_itself in [true, false] {
        let (mounts, runner) = going_at("up");
        let mut ctx = machine("launch-nobody", mounts, &runner, running());
        if by_itself {
            ctx = ctx.by_itself();
        }
        let lost = every_way(&ctx, 0).await.ok().flatten();
        let command = lost.and_then(|one| one.remedies.first()?.detail.clone());
        assert_eq!(command.as_deref(), by_itself.then_some("lemonfiber up"));
    }
}

/// What ran before a start and holds the folder from before the drive is restarted once the
/// start came up, since a start leaves it as it is; what sees the drive is not, nor is anything
/// where the start failed.
#[tokio::test(start_paused = true)]
async fn what_ran_before_and_does_not_see_the_drive_is_restarted() {
    let went_well = || Ok::<Output, Failure>(spoke(""));
    for (inside, answer, restarted) in [
        ("2\n1\n", went_well(), true),
        ("9\n1\n", went_well(), false),
        ("2\n1\n", Ok(refused("no")), false),
    ] {
        let mounts = Arc::new(Mounts::default()).mounted(DRIVE, Presence::On(9));
        let runner = Arc::new(Recording::answering(answer));
        let engine = running().answering_exec(ExecOutput {
            status: Some(0),
            stdout: inside.to_owned(),
        });
        let ctx = machine("launch-blind", mounts, &runner, engine);
        let services = named(&["jellyfin"]);
        let before = Containers::read(&ctx).await;

        let launched = Launch::of(&ctx, &services).beside(&before).run(&up()).await;

        assert!(launched.is_ok_and(|one| one.lost.is_none()));
        let again = told(&runner) == ["docker restart id-jellyfin"];
        assert_eq!(again, restarted, "{inside}");
    }
}

/// A start of nothing that mounts the library asks for no drive, and neither does one where the
/// engine runs on another machine, whose drives are not this one's.
#[tokio::test]
async fn a_start_with_no_library_here_asks_for_no_drive() {
    let gone = || Arc::new(Drive::settling(vec![Presence::Gone]));
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = machine("launch-apart", gone(), &runner, running());
    let mut reader = a_placed("reader", &[], None);
    reader.takes_data = true;
    let installed = an_installed("shelf", vec![reader, a_placed("shelf-adapter", &[], None)]);
    let of = |services: &[&str]| Launch::of_a_plugin(&ctx, &installed, &named(services));

    assert!(of(&["shelf-adapter"]).run(&up()).await.is_ok());
    assert!(of(&["reader", "shelf-adapter"]).run(&up()).await.is_err());
    assert!(of(&["nobodys"]).run(&up()).await.is_err());

    let mut remote = machine("launch-remote", gone(), &runner, running());
    remote.settings.docker = Target::at("tcp://192.168.1.9:2376", Origin::Variable);
    let launch = Launch::of(&remote, &named(&["jellyfin"]));
    assert!(launch.run(&up()).await.is_ok_and(|one| one.lost.is_none()));
    let root = PathBuf::from(LIBRARY);
    let volume = remote.seams.volume.as_ref();
    let standing = grounded::standing(&remote, volume, &root).await;
    assert!(matches!(standing, Standing::On(_)));
}

/// What a loss leaves of a run is the loss.
#[test]
fn a_run_whose_drive_went_is_no_run_at_all() {
    let of = |lost| Launched::<()> {
        ran: Ok(spoke("")),
        lost,
    };
    assert!(of(None).whole().is_ok_and(|ran| ran.is_ok()));
    let refusal = crate::app::engine::grounded::never_appeared(&PathBuf::from(LIBRARY));
    assert!(of(Some(Box::new(refusal))).whole().is_err());
}

/// What a launch stopped stands in the history as its own act.
#[tokio::test(start_paused = true)]
async fn what_was_stopped_stands_in_the_history() {
    let (mounts, runner) = going_at("up");
    let ctx = machine("launch-history", mounts, &runner, running());
    let _ = every_way(&ctx, 0).await;
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let at = env.with_file_name(crate::config::paths::JOURNAL);
    let kept = crate::app::recover::journal_at(&at).ok();
    let kept = kept.map(|kept| kept.changes().to_vec()).unwrap_or_default();
    assert!(kept.iter().any(|one| one.operation == START
        && matches!(&one.kind, Kind::Ran { service, running: false } if service == "jellyfin")));
}

/// Start `services` as somebody watching the start does.
async fn watched(ctx: &Ctx, services: &[String]) -> Result<(), Box<Problem>> {
    let start = crate::app::engine::start_progress(ctx, &[], services, None);
    let (mut progress, before) = Box::pin(start).await?;
    while progress.recv().await.is_some() {}
    let ended = crate::app::engine::started(ctx, &[], services, (Some(0), &before));
    Box::pin(ended).await.map(drop)
}

/// Every act that starts one service by its name answers that the drive went meanwhile, and not
/// that the service was started.
#[tokio::test(start_paused = true)]
async fn every_act_that_starts_one_service_says_the_drive_went() {
    for act in ["alone", "parted", "watched"] {
        let (mounts, runner) = going_at("up");
        let mut ctx = machine("launch-act", mounts, &runner, running());
        ctx.stack = crate::test_support::unguarded_stack();
        let services = named(&["jellyfin"]);
        let stack = ctx.settings.stack_dir.clone().unwrap_or_default();

        let said = match act {
            "alone" => {
                let started = crate::app::engine::started_alone(&ctx, &services);
                Box::pin(started).await.err().map(|one| one.summary)
            }
            "parted" => {
                let started = crate::app::engine::ran(&ctx, &stack, "jellyfin", true);
                Box::pin(started).await.err()
            }
            _ => watched(&ctx, &services).await.err().map(|one| one.summary),
        };

        assert!(
            said.as_ref()
                .is_some_and(|said| said.contains("went away while services were starting")),
            "{act}: {said:?}"
        );
    }
}
