use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use super::{rereading, watching};
use crate::app::watch::supervise;
use crate::app::Ctx;
use crate::config::paths::Paths;
use crate::model::SupervisionReport;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::filesystem::{Presence, Volume};
use crate::ports::process::{Failure, Output};
use crate::test_support::{spoke, Reporting};
use lemonfiber_fixtures::mounted::Drive;
use lemonfiber_fixtures::support::{Keyed, Recording};

/// A drive that is there for two looks.
fn pulled() -> Drive {
    Drive::playing(vec![Presence::On(9), Presence::On(9)])
}

async fn guarding(ctx: &Ctx, drive: &dyn Volume) -> Option<SupervisionReport> {
    let forms = ["library".to_owned()];
    supervise(ctx, drive, &forms, Duration::ZERO).await.ok()
}

fn holding(service: &str, project: &str, mounts: &[(&str, &str)]) -> Reporting {
    Reporting::holding(&[service], Lifecycle::Running, Health::Healthy)
        .belonging_to(project)
        .mounting(mounts)
}

fn stop(ids: &[&str]) -> Vec<String> {
    ["docker", "stop"]
        .iter()
        .chain(ids)
        .map(|word| (*word).to_owned())
        .collect()
}

/// The files a run beneath `held` keeps.
fn kept(held: &Path) -> Paths {
    Paths::rooted(&held.join("config"), &held.join("data"))
}

/// A project of its own holding `services`, each over a folder beneath the data location, beside one of somebody else's on the same drive.
fn beside_a_stranger(services: &[&str]) -> Reporting {
    let drive = [("/data", "/data")];
    let beneath = [("/data/tv", "/tv")];
    services
        .iter()
        .map(|service| holding(service, "mine", &beneath))
        .fold(
            holding("jellyfin", "somebodys", &drive),
            Reporting::alongside,
        )
}

/// Settings naming that project and the data location.
fn mine(env: &Path) {
    assert!(std::fs::write(env, "LEMONFIBER_PROJECT=mine\nDATA_ROOT=/data\n").is_ok());
}

/// Settings that went with the drive are not those of a machine nobody has set up: what is
/// stopped is what the watch guarded of the project it guarded, by the containers themselves,
/// and nothing is written where the drive was.
#[tokio::test]
async fn a_drive_that_takes_the_settings_along_stops_what_it_was_guarding() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = watching(Ok(spoke("")), Some("/data"));
    ctx.seams.engine = Arc::new(beside_a_stranger(&["jellyfin", "sonarr"]));
    ctx.seams.runner = runner.clone();
    let (held, ctx) = rereading(ctx, "watch-taken-along", mine);
    let config = kept(&held).config_dir().to_path_buf();

    let report = guarding(&ctx, &pulled().taking(&config)).await;

    let outside = crate::model::Unguarded {
        service: "sonarr".to_owned(),
        command: stop(&["id-sonarr"]),
    };
    let report = report.map(|one| (one.stopped, one.services, one.unstopped, one.outside));
    let jellyfin = vec!["jellyfin".to_owned()];
    assert_eq!(report, Some((true, jellyfin, vec![], vec![outside])));
    assert_eq!(runner.seen(), vec![stop(&["id-jellyfin"])]);
    assert!(!config.exists());
}

/// Where the project cannot be stopped as one, each container of it is, one that hangs holding
/// up no other, and what was stopped is written down with the settings.
#[tokio::test(start_paused = true)]
async fn a_container_that_hangs_holds_up_no_other_and_is_named() {
    let composeless = Failure::NotFound {
        program: "docker".to_owned(),
    };
    let answers = vec![("compose", Err(composeless))];
    let runner = Keyed::hanging_on("id-sonarr", answers, Ok(spoke("")));
    let mut ctx = watching(Ok(spoke("")), Some("/data"));
    ctx.seams.engine = Arc::new(beside_a_stranger(&["jellyfin", "sonarr"]));
    ctx.seams.runner = runner.clone();
    let (held, mut ctx) = rereading(ctx, "watch-hung-container", mine);
    ctx.settings.env_file = Some(kept(&held).env_file());
    let forms = ["full".to_owned()];

    let drive = pulled();
    let report = supervise(&ctx, &drive, &forms, Duration::ZERO).await.ok();

    let report = report.map(|one| (one.stopped, one.services, one.unstopped));
    let left = crate::model::Unstopped {
        service: "sonarr".to_owned(),
        because: "it had not stopped after 60 seconds".to_owned(),
    };
    assert_eq!(
        report,
        Some((false, vec!["jellyfin".to_owned()], vec![left]))
    );
    let mut stops = runner.seen();
    stops.retain(|argv| argv.starts_with(&stop(&[])));
    stops.sort();
    let each = vec![stop(&["id-jellyfin"]), stop(&["id-sonarr"])];
    assert_eq!(stops, each);
    let journal = crate::app::recover::journal_at(&kept(&held).journal()).ok();
    let written: Vec<crate::journal::Kind> = journal
        .iter()
        .flat_map(|journal| journal.changes().iter().map(|change| change.kind.clone()))
        .filter(|kind| matches!(kind, crate::journal::Kind::Ran { .. }))
        .collect();
    let stopped = crate::journal::Kind::Ran {
        service: "jellyfin".to_owned(),
        running: false,
    };
    assert_eq!(written, vec![stopped]);
}

/// A container the engine will not stop is named with what the engine said, or with why it
/// could not be asked.
#[tokio::test]
async fn a_container_that_will_not_stop_is_named_with_why() {
    let refused = Output {
        status: Some(1),
        stdout: String::new(),
        stderr: "permission denied\n".to_owned(),
    };
    let missing = Failure::NotFound {
        program: "docker".to_owned(),
    };
    for (answer, why) in [(Ok(refused), "permission denied"), (Err(missing), "docker")] {
        let mut ctx = watching(answer, Some("/data"));
        ctx.seams.engine = Arc::new(holding("jellyfin", "lemonfiber", &[]));

        let report = guarding(&ctx, &pulled()).await;

        assert!(
            report.as_ref().is_some_and(|one| !one.stopped
                && one.services.is_empty()
                && one.unstopped.iter().any(|left| left.because.contains(why))),
            "{report:?}"
        );
    }
}

/// Records that cannot be written end no stop.
#[tokio::test]
async fn a_journal_that_cannot_be_written_ends_no_stop() {
    let mut ctx = watching(Ok(spoke("")), Some("/data"));
    ctx.seams.engine = Arc::new(beside_a_stranger(&["jellyfin"]));
    let (held, mut ctx) = rereading(ctx, "watch-unwritten", mine);
    ctx.settings.env_file = Some(kept(&held).env_file());
    assert!(std::fs::create_dir_all(kept(&held).journal()).is_ok());

    let report = guarding(&ctx, &pulled()).await;

    let report = report.map(|one| (one.stopped, one.services));
    assert_eq!(report, Some((true, vec!["jellyfin".to_owned()])));
}

/// Settings that answer nobody who reads them.
#[cfg(unix)]
fn never_answering(env: &Path) {
    let made = std::process::Command::new("mkfifo").arg(env).status();
    assert!(made.is_ok_and(|status| status.success()));
}

/// Settings on a drive that answers nothing hold up neither the guarding nor the stop, whether
/// they went silent while the guard ran or before it had worked out what its forms come to.
#[cfg(unix)]
#[tokio::test]
async fn settings_that_never_answer_hold_up_neither_the_guarding_nor_the_stop() {
    for from_the_start in [false, true] {
        let mut ctx = watching(Ok(spoke("")), Some("/data"));
        ctx.seams.engine = Arc::new(super::a_service_running());
        let (held, mut ctx) = rereading(ctx, "watch-never-answers", never_answering);
        let env = kept(&held).env_file();
        ctx.settings.env_file = from_the_start.then(|| env.clone());
        let (ended, ending) = std::sync::mpsc::channel();
        let answering = std::thread::spawn(move || {
            let in_time = ending.recv_timeout(Duration::from_secs(30)).is_ok();
            let answering = std::fs::OpenOptions::new().write(true).open(&env);
            assert!(std::fs::remove_file(&env).is_ok());
            drop(answering);
            in_time
        });

        let report = guarding(&ctx, &pulled()).await;

        let _ = ended.send(());
        let in_time = answering.join().is_ok_and(|in_time| in_time);
        assert!(in_time, "from the start: {from_the_start}");
        assert_eq!(report.map(|one| one.stopped), Some(true));
    }
}
