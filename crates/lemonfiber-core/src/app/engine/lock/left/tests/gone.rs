use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::machine::{Booted, Living};
use lemonfiber_fixtures::stopping::Leaving;

use super::{claimed, left_running, machine, process};
use crate::app::Ctx;
use crate::ports::process::Traced;

/// A machine that says it started `at`, whose stack a run that is gone holds since the second
/// 1000, `traced` being what that run left running, and what is said on it.
async fn left_by_one_gone(at: Option<u64>, traced: Traced) -> (Ctx, Arc<Leaving>, Arc<Heard>) {
    let (mut ctx, _runner) = machine(&[]);
    let runner = Arc::new(Leaving::tracing(traced));
    ctx.seams.runner = Arc::clone(&runner) as Arc<_>;
    let heard = Arc::new(Heard::default());
    let ctx = ctx
        .with_narrator(Arc::clone(&heard) as Arc<_>)
        .with_running(Living::saying(&[Some(false)]))
        .with_started(Arc::new(Booted { at, power: None }));
    let theirs = format!("{}\n1000\nup", std::process::id().wrapping_add(1));
    let lock = PathBuf::from("/config/lifecycle.lock");
    ctx.seams.filesystem.write(&lock, &theirs).await;
    (ctx, runner, heard)
}

/// What is said where the stack is taken from that run.
async fn said_of(at: Option<u64>, traced: Traced) -> String {
    let (ctx, _runner, heard) = left_by_one_gone(at, traced).await;
    assert!(claimed(&ctx, "down").await.is_ok());
    let said = heard.said().join(" / ");
    assert!(said.contains("taking the stack"), "{said}");
    said
}

/// A run that was killed stopped nothing, so whoever takes its stack is told; a machine that
/// restarted since runs nothing of it any more.
#[tokio::test]
async fn what_a_run_that_has_gone_had_started_is_said_to_go_on_unless_the_machine_restarted() {
    let goes_on = "What it had started may still run";
    for at in [Some(999), Some(1_000), None] {
        let said = said_of(at, Traced::default()).await;
        assert!(said.contains(goes_on) && said.contains("ps -A"), "{said}");
    }
    let said = said_of(Some(1_001), Traced::default()).await;
    assert!(!said.contains(goes_on), "{said}");
}

#[tokio::test]
async fn nothing_is_said_to_go_on_where_every_process_was_looked_at_and_none_does() {
    let every = Traced {
        running: Vec::new(),
        every: true,
    };
    let said = said_of(None, every).await;
    assert!(said.ends_with("taking the stack"), "{said}");
}

#[tokio::test(start_paused = true)]
async fn a_program_a_run_that_has_gone_left_is_named_and_waited_for() {
    let docker = process(41, "docker");
    let traced = Traced {
        running: vec![docker.clone()],
        every: false,
    };
    let (ctx, runner, heard) = left_by_one_gone(None, traced).await;

    let refused = claimed(&ctx, "down").await.err();
    assert!(
        refused.is_some_and(|problem| problem.summary.contains("docker (process 41)")),
        "{:?}",
        heard.said()
    );
    assert_eq!(left_running(&ctx).await, [docker]);

    let began = tokio::time::Instant::now();
    let (taken, ()) = tokio::join!(claimed(&ctx, "down"), async {
        tokio::time::sleep(Duration::from_secs(1)).await;
        runner.all_ended();
    });
    assert!(taken.is_ok());
    assert!(began.elapsed() > Duration::from_secs(1));
}

#[tokio::test]
async fn a_connection_a_run_that_has_gone_left_open_is_named_and_not_waited_for() {
    let traced = Traced {
        running: vec![process(41, "ssh")],
        every: true,
    };
    let said = said_of(None, traced).await;
    assert!(
        said.contains("does not change the stack: ssh (process 41)"),
        "{said}"
    );
}

#[tokio::test]
async fn nothing_of_a_run_that_has_gone_is_waited_for_once_the_machine_restarted() {
    let traced = Traced {
        running: vec![process(41, "docker")],
        every: false,
    };
    let said = said_of(Some(1_001), traced).await;
    assert!(said.ends_with("taking the stack"), "{said}");
}
