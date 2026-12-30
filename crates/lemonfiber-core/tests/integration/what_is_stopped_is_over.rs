//! Work ended before it finishes takes with it everything its program started, before the
//! stack is anybody else's.
//!
//! Driven over the runner this machine has, with a program that starts another and waits
//! for it, which is how `docker` runs a Compose command.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use lemonfiber_adapters::Local;
use lemonfiber_core::app::{dispatch, Command, Ctx};
use lemonfiber_core::config::Settings;
use lemonfiber_core::ports::process::{Emitted, Failure, Output, Progress, Runner};
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::spoke;

/// How long anything here is waited for.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long the program that was started goes on for.
const GOES_ON: Duration = Duration::from_secs(3);

/// A runner whose start of the stack is `start`, run for real, and which answers every
/// other program without running it.
struct Starting {
    start: Vec<String>,
    /// Whether what the start says is read as it says it.
    streamed: bool,
}

#[async_trait]
impl Runner for Starting {
    async fn run(&self, argv: &[String]) -> Result<Output, Failure> {
        if argv.iter().any(|word| word == "up") {
            return Local.run(&self.start).await;
        }
        Ok(spoke(""))
    }

    async fn stream(&self, argv: &[String]) -> Result<Emitted, Failure> {
        if self.streamed && argv.iter().any(|word| word == "up") {
            return Local.stream(&self.start).await;
        }
        let said = self.run(argv).await?;
        let (sender, receiver) = tokio::sync::mpsc::channel(1);
        let _ = sender.send(Progress::Ended(said.status)).await;
        Ok(Emitted::of(receiver))
    }
}

/// The shell itself, where `sh` names a launcher that starts it.
async fn shell() -> String {
    let asked = "command -v cygpath >/dev/null && cygpath -w /usr/bin/sh || echo sh";
    Local
        .run(&["sh", "-c", asked].map(str::to_owned))
        .await
        .map(|output| output.stdout.trim().to_owned())
        .unwrap_or_default()
}

/// A machine keeping its settings in `dir`, whose start of the stack is `start`.
fn machine(dir: &Path, start: Vec<String>, streamed: bool) -> Ctx {
    lemonfiber_testing::a_context()
        .runner(Arc::new(Starting { start, streamed }))
        .images(lemonfiber_fixtures::pulled::Pulled::holding(Vec::new()))
        .settings(Settings {
            env_file: Some(dir.join(".env")),
            ..Settings::default()
        })
        .build()
}

/// Whether `holds` comes to be true while it is waited for.
async fn in_time(holds: impl Fn() -> bool) -> bool {
    let waited = async {
        while !holds() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(PATIENCE, waited).await.is_ok()
}

/// The stack is given back only once nothing of the start it was taken for goes on.
async fn ended_part_way(name: &str, streamed: bool) {
    let scratch = Scratch::new(name);
    let dir: PathBuf = scratch.path().to_path_buf();
    let (begun, went_on) = (dir.join("begun"), dir.join("went-on"));
    let lock = dir.join("lifecycle.lock");
    let script = format!(
        "PATH=/usr/bin:/bin:$PATH; (echo on > '{}'; sleep {}; echo on > '{}'); true",
        begun.display(),
        GOES_ON.as_secs(),
        went_on.display(),
    );
    let ctx = machine(&dir, vec![shell().await, "-c".to_owned(), script], streamed);
    let work = tokio::spawn(async move {
        let start = Command::Up {
            forms: Vec::new(),
            offer: None,
        };
        dispatch(start, &ctx).await.map(|_| ())
    });
    assert!(
        in_time(|| begun.exists() || work.is_finished()).await && begun.exists(),
        "the start began"
    );
    assert!(lock.exists(), "and holds the stack");

    work.abort();
    assert!(in_time(|| !lock.exists()).await, "the stack is given back");

    tokio::time::sleep(GOES_ON + Duration::from_secs(1)).await;
    assert!(!went_on.exists(), "what the start began went on after it");
}

#[tokio::test]
async fn a_start_ended_part_way_is_over_before_the_stack_is_given_back() {
    ended_part_way("start-ended-part-way", false).await;
}

#[tokio::test]
async fn a_start_read_as_it_goes_is_over_before_the_stack_is_given_back() {
    ended_part_way("start-read-as-it-goes", true).await;
}
