//! Work ended before it finishes takes with it everything its program started, before the
//! stack is anybody else's.
//!
//! Driven over the runner this machine has, with a program that starts another and waits
//! for it, which is how `docker` runs a Compose command.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_adapters::Local;
use lemonfiber_core::app::{claimed, dispatch, released, Command, Ctx};
use lemonfiber_core::config::Settings;
use lemonfiber_core::ports::process::Runner as _;
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::stopping::Passing;

/// How long anything here is waited for.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long the program that was started goes on for.
const GOES_ON: Duration = Duration::from_secs(3);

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
        .runner(Arc::new(Passing {
            word: "up",
            program: start,
            streamed,
            over: Arc::new(Local),
        }))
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

#[tokio::test]
async fn a_claim_that_names_only_what_has_ended_is_taken_at_once() {
    let scratch = Scratch::new("only-what-has-ended");
    let lock = scratch.path().join("lifecycle.lock");
    let left = "1\n2\nup\nleft 4000000000 7 3 docker-compose";
    assert!(std::fs::write(&lock, left).is_ok());
    let heard = Arc::new(Heard::default());
    let ctx =
        machine(scratch.path(), Vec::new(), false).with_narrator(Arc::clone(&heard) as Arc<_>);

    let held = claimed(&ctx, "down").await;

    assert!(held.is_ok());
    let claim = std::fs::read_to_string(&lock).unwrap_or_default();
    assert!(claim.ends_with("down"), "{claim}");
    assert_eq!(
        heard.said(),
        ["everything an operation that was stopped had started has ended — taking the stack"]
    );
    if let Ok(claim) = held {
        released(claim).await;
    }
    assert!(!lock.exists());
}
