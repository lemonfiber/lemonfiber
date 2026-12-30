use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lemonfiber_fixtures::remembering::Remembering;

use super::super::{claimed, left_running, released};
use super::{listed, named, naming};
use crate::app::Ctx;
use crate::ports::process::{Failure, Output, Runner, Survivor};
use crate::test_support::a_context;

/// A runner that could not end `left`, of which what is in `standing` still runs.
#[derive(Default)]
struct Leaving {
    left: Mutex<Vec<Survivor>>,
}

#[async_trait]
impl Runner for Leaving {
    async fn run(&self, _argv: &[String]) -> Result<Output, Failure> {
        Err(Failure::NotFound {
            program: "nothing".to_owned(),
        })
    }

    async fn remaining(&self) -> Vec<Survivor> {
        self.left
            .lock()
            .map(|left| left.clone())
            .unwrap_or_default()
    }

    async fn standing(&self, these: &[Survivor]) -> Vec<Survivor> {
        let left = self.remaining().await;
        let still = these.iter().filter(|one| left.contains(one));
        still.cloned().collect()
    }
}

/// A process called `name`.
fn process(pid: u32, name: &str) -> Survivor {
    Survivor {
        pid,
        started: 1_786_147_200,
        name: name.to_owned(),
    }
}

/// A machine whose files are held in memory, a stop on it leaving `left`.
fn machine(left: &[Survivor]) -> (Ctx, Arc<Leaving>) {
    let runner = Arc::new(Leaving {
        left: Mutex::new(left.to_vec()),
    });
    let mut ctx = a_context()
        .runner(Arc::clone(&runner) as Arc<dyn Runner>)
        .build()
        .with_filesystem(Arc::new(Remembering::default()));
    ctx.settings.env_file = Some(PathBuf::from("/config/.env"));
    (ctx, runner)
}

/// `runner` with nothing left running any more.
fn all_ended(runner: &Leaving) {
    if let Ok(mut left) = runner.left.lock() {
        left.clear();
    }
}

#[test]
fn a_claim_reads_back_each_process_it_names() {
    let left = [process(41, "docker compose"), process(42, "")];
    let written = naming("12\n34\nup", &left);
    assert_eq!(named(&written), left);
    assert_eq!(naming(&written, &left), written);
    assert!(named("12\n34\nup").is_empty());
    assert!(named("12\n34\nup\nleft forty 1 git\nheld 1 2 git").is_empty());
    let odd = naming("1\n2\nup", &[process(7, "a\nname")]);
    assert_eq!(named(&odd), [process(7, "a name")]);
    assert_eq!(listed(&left[..1]), "docker compose (process 41)");
}

#[tokio::test(start_paused = true)]
async fn the_stack_is_not_given_back_while_something_of_a_stopped_operation_runs() {
    let compose = process(41, "docker-compose");
    let (ctx, runner) = machine(std::slice::from_ref(&compose));
    let first = claimed(&ctx, "up").await;
    assert!(first.is_ok());
    if let Ok(claim) = first {
        released(claim).await;
    }
    assert_eq!(left_running(&ctx).await, [compose]);

    let refused = claimed(&ctx, "down").await.err();
    assert!(
        refused.as_ref().is_some_and(|problem| problem
            .summary
            .contains("docker-compose (process 41)")
            && problem.summary.contains("(up)")),
        "{refused:?}"
    );

    all_ended(&runner);
    assert!(left_running(&ctx).await.is_empty());
    assert!(claimed(&ctx, "down").await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn a_run_that_waits_takes_the_stack_once_everything_has_ended() {
    let (ctx, runner) = machine(&[process(41, "git")]);
    if let Ok(claim) = claimed(&ctx, "update").await {
        released(claim).await;
    }
    let waiting = claimed(&ctx, "up");
    let ending = async {
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        all_ended(&runner);
    };
    let began = tokio::time::Instant::now();
    let (taken, ()) = tokio::join!(waiting, ending);
    assert!(taken.is_ok());
    assert!(began.elapsed() < std::time::Duration::from_secs(60));
}

#[tokio::test(start_paused = true)]
async fn force_takes_the_stack_from_what_still_runs() {
    let (mut ctx, _runner) = machine(&[process(41, "git")]);
    if let Ok(claim) = claimed(&ctx, "update").await {
        released(claim).await;
    }
    ctx.force = true;
    assert!(claimed(&ctx, "up").await.is_ok());
}
