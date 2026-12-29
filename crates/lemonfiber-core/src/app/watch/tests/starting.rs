use std::io::Write as _;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{rereading, watching};
use crate::app::watch::supervise;
use crate::config::paths::Paths;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::filesystem::Presence;
use crate::test_support::{spoke, Reporting};
use lemonfiber_fixtures::mounted::Drive;
use lemonfiber_fixtures::ports::Ticking;
use lemonfiber_fixtures::support::Recording;

/// What the settings hold once they answer.
const MINE: &str = "LEMONFIBER_PROJECT=mine\nDATA_ROOT=/data\n";

/// Settings at `env` that answer nothing, also reached at `pipe`.
fn silent(env: &Path, pipe: &Path) {
    let made = std::process::Command::new("mkfifo").arg(pipe).status();
    assert!(made.is_ok_and(|status| status.success()));
    assert!(std::fs::hard_link(pipe, env).is_ok());
}

/// Have the settings at `env` answer from now on, and what already asked them at `pipe`.
fn answering(env: &Path, pipe: &Path) {
    let written = env.with_extension("written");
    assert!(std::fs::write(&written, MINE).is_ok());
    assert!(std::fs::rename(&written, env).is_ok());
    let asked = std::fs::OpenOptions::new().write(true).open(pipe);
    assert!(asked.is_ok_and(|mut asked| asked.write_all(MINE.as_bytes()).is_ok()));
}

/// Settings that do not answer as a guard starts are no loss: it stops nothing while the drive
/// is there, and learns what is its own once they answer.
#[tokio::test]
async fn silent_settings_stop_nothing_and_are_learnt_once_they_answer() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = watching(Ok(spoke("")), Some("/data"));
    let mine = Reporting::holding(&["jellyfin", "sonarr"], Lifecycle::Running, Health::Healthy);
    ctx.seams.engine = Arc::new(mine.belonging_to("mine").mounting(&[("/data", "/data")]));
    ctx.seams.runner = runner.clone();
    ctx.seams.clock = Arc::new(Ticking::by(Duration::from_secs(61)));
    let (held, mut ctx) = rereading(ctx, "watch-silent-start", |env| {
        silent(env, &env.with_extension("pipe"));
    });
    let paths = Paths::rooted(&held.join("config"), &held.join("data"));
    let env = paths.env_file();
    ctx.settings.env_file = Some(env.clone());
    let drive = Drive::playing(vec![Presence::On(9); 60]).taking(paths.config_dir());
    let drive = Arc::new(drive);
    let (looked, ran) = (Arc::clone(&drive), Arc::clone(&runner));
    let answers = std::thread::spawn(move || {
        let began = Instant::now();
        while looked.looked() < 10 && began.elapsed() < Duration::from_secs(60) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let while_silent = (looked.looked(), ran.seen());
        answering(&env, &env.with_extension("pipe"));
        while_silent
    });

    let forms = ["library".to_owned()];
    let every = Duration::from_millis(100);
    let report = supervise(&ctx, drive.as_ref(), &forms, every).await.ok();

    let while_silent = answers.join().ok();
    assert!(
        while_silent
            .as_ref()
            .is_some_and(|(looks, ran)| *looks >= 10 && ran.is_empty()),
        "{while_silent:?}"
    );
    let stopped = report.map(|one| (one.stopped, one.services));
    assert_eq!(stopped, Some((true, vec!["jellyfin".to_owned()])));
    let stop = ["docker", "stop", "id-jellyfin"].map(str::to_owned);
    assert_eq!(runner.seen(), vec![stop.to_vec()]);
}
