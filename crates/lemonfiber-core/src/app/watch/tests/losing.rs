use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;

use super::{nothing_running, rereading, watching};
use crate::app::watch::supervise;
use crate::app::Ctx;
use crate::config::paths::Paths;
use crate::model::SupervisionReport;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::filesystem::{Presence, Volume};
use crate::ports::process::{Failure, Output, Runner};
use crate::test_support::{spoke, Reporting};
use lemonfiber_fixtures::support::Recording;

/// A drive that is there for two looks, and takes what is at `with` along as it goes.
struct Pulled {
    with: PathBuf,
    looks: AtomicUsize,
}

impl Pulled {
    fn taking(with: &Path) -> Self {
        Self {
            with: with.to_path_buf(),
            looks: AtomicUsize::new(0),
        }
    }
}

#[async_trait]
impl Volume for Pulled {
    async fn presence(&self, _path: &Path) -> Presence {
        if self.looks.fetch_add(1, Ordering::SeqCst) < 2 {
            return Presence::On(9);
        }
        let _ = std::fs::remove_dir_all(&self.with);
        Presence::Gone
    }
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

/// A project of its own holding `services`, beside one of somebody else's on the same drive.
fn beside_a_stranger(services: &[&str]) -> Reporting {
    let drive = [("/data", "/data")];
    services
        .iter()
        .map(|service| holding(service, "mine", &drive))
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

    let report = guarding(&ctx, &Pulled::taking(&config)).await;

    let outside = crate::model::Outside {
        service: "sonarr".to_owned(),
        command: stop(&["id-sonarr"]),
    };
    let report = report.map(|one| (one.stopped, one.services, one.unstopped, one.outside));
    let jellyfin = vec!["jellyfin".to_owned()];
    assert_eq!(report, Some((true, jellyfin, vec![], vec![outside])));
    assert_eq!(runner.seen(), vec![stop(&["id-jellyfin"])]);
    assert!(!config.exists());
}

/// A runner whose engine takes no compose command, and never answers for `hung`.
struct Composeless {
    answers: Recording,
    hung: &'static str,
}

impl Composeless {
    fn hanging_on(hung: &'static str) -> Arc<Self> {
        Arc::new(Self {
            answers: Recording::answering(Ok(spoke(""))),
            hung,
        })
    }
}

#[async_trait]
impl Runner for Composeless {
    async fn run(&self, argv: &[String]) -> Result<Output, Failure> {
        let says = |said: &str| argv.iter().any(|word| word == said);
        if says("compose") {
            return Err(Failure::NotFound {
                program: "docker".to_owned(),
            });
        }
        if says(self.hung) {
            std::future::pending::<()>().await;
        }
        self.answers.run(argv).await
    }

    async fn run_with(
        &self,
        argv: &[String],
        _env: &[(String, String)],
    ) -> Result<Output, Failure> {
        self.run(argv).await
    }
}

/// Where the project cannot be stopped as one, each container of it is, one that hangs holding
/// up no other, and what was stopped is written down with the settings.
#[tokio::test(start_paused = true)]
async fn a_container_that_hangs_holds_up_no_other_and_is_named() {
    let runner = Composeless::hanging_on("id-sonarr");
    let mut ctx = watching(Ok(spoke("")), Some("/data"));
    ctx.seams.engine = Arc::new(beside_a_stranger(&["jellyfin", "sonarr"]));
    ctx.seams.runner = runner.clone();
    let (held, mut ctx) = rereading(ctx, "watch-hung-container", mine);
    ctx.settings.env_file = Some(kept(&held).env_file());
    let forms = ["full".to_owned()];

    let drive = Pulled::taking(Path::new(""));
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
    assert_eq!(runner.answers.seen(), vec![stop(&["id-jellyfin"])]);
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

        let report = guarding(&ctx, &Pulled::taking(Path::new(""))).await;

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

    let report = guarding(&ctx, &Pulled::taking(Path::new(""))).await;

    let report = report.map(|one| (one.stopped, one.services));
    assert_eq!(report, Some((true, vec!["jellyfin".to_owned()])));
}

/// Settings on a drive that answers nothing hold up neither the guarding nor the stop.
#[cfg(unix)]
#[tokio::test]
async fn settings_that_never_answer_hold_up_neither_the_guarding_nor_the_stop() {
    let mut ctx = watching(Ok(spoke("")), Some("/data"));
    ctx.seams.engine = Arc::new(nothing_running());
    let (held, ctx) = rereading(ctx, "watch-never-answers", |env| {
        let made = std::process::Command::new("mkfifo").arg(env).status();
        assert!(made.is_ok_and(|status| status.success()));
    });
    let env = kept(&held).env_file();

    let limit = Duration::from_secs(30);
    let report = tokio::time::timeout(limit, guarding(&ctx, &Pulled::taking(Path::new("")))).await;

    let answering = std::fs::OpenOptions::new().write(true).open(&env);
    assert!(std::fs::remove_file(&env).is_ok());
    drop(answering);
    assert_eq!(report.ok().flatten().map(|one| one.stopped), Some(true));
}
