use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::machine::{Booted, Living};
use lemonfiber_fixtures::remembering::Remembering;
use lemonfiber_fixtures::stopping::Leaving;

use super::super::{claimed, left_running, released, Claim};
use super::{listed, named, naming};
use crate::app::Ctx;
use crate::ports::process::{Runner as _, Survivor};
use crate::test_support::a_context;

/// A process called `name`.
fn process(pid: u32, name: &str) -> Survivor {
    Survivor {
        pid,
        started: 1_786_147_200,
        name: name.to_owned(),
        booted: 1_786_140_000,
    }
}

/// Held by each test that gives back every claim this process owes, whichever test owes it.
static ENDS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A machine whose files are held in memory, a stop on it leaving `left`.
fn machine(left: &[Survivor]) -> (Ctx, Arc<Leaving>) {
    let runner = Arc::new(Leaving::these(left));
    let mut ctx = a_context()
        .runner(Arc::clone(&runner) as Arc<_>)
        .build()
        .with_filesystem(Arc::new(Remembering::default()));
    ctx.settings.env_file = Some(PathBuf::from("/config/.env"));
    (ctx, runner)
}

/// The operation `doing`, over with what could not be ended left of it.
async fn over(ctx: &Ctx, doing: &str) {
    let claim = claimed(ctx, doing).await;
    assert!(claim.is_ok());
    if let Ok(claim) = claim {
        let _worked = claim.working(ctx);
        released(claim).await;
    }
}

#[test]
fn a_claim_reads_back_each_process_it_names() {
    let left = [process(41, "docker compose"), process(42, "")];
    let written = naming("12\n34\nup", &left);
    assert_eq!(named(&written), left);
    assert_eq!(naming(&written, &left), written);
    assert!(named("12\n34\nup").is_empty());
    assert!(named("12\n34\nup\nleft forty 1 0 git\nheld 1 2 0 git").is_empty());
    let odd = naming("1\n2\nup", &[process(7, "a\nname")]);
    assert_eq!(named(&odd), [process(7, "a name")]);
    assert_eq!(listed(&left[..1]), "docker compose (process 41)");
}

#[tokio::test(start_paused = true)]
async fn the_stack_is_not_given_back_while_something_of_a_stopped_operation_runs() {
    let compose = process(41, "docker-compose");
    let (ctx, runner) = machine(std::slice::from_ref(&compose));
    over(&ctx, "up").await;
    assert_eq!(left_running(&ctx).await, [compose]);

    let refused = claimed(&ctx, "down").await.err();
    assert!(
        refused.as_ref().is_some_and(|problem| problem
            .summary
            .contains("docker-compose (process 41)")
            && problem.summary.contains("(up)")),
        "{refused:?}"
    );

    runner.all_ended();
    assert!(left_running(&ctx).await.is_empty());
    assert!(claimed(&ctx, "down").await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn a_run_that_waits_takes_the_stack_once_everything_has_ended() {
    let (ctx, runner) = machine(&[process(41, "git")]);
    over(&ctx, "update").await;
    let waiting = claimed(&ctx, "up");
    let ending = async {
        tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        runner.all_ended();
    };
    let began = tokio::time::Instant::now();
    let (taken, ()) = tokio::join!(waiting, ending);
    assert!(taken.is_ok());
    assert!(began.elapsed() < std::time::Duration::from_secs(60));
}

#[tokio::test(start_paused = true)]
async fn force_takes_the_stack_from_what_still_runs() {
    let (mut ctx, _runner) = machine(&[process(41, "git")]);
    over(&ctx, "update").await;
    ctx.force = true;
    assert!(claimed(&ctx, "up").await.is_ok());
}

#[tokio::test]
async fn a_rehearsal_beside_what_still_runs_says_what_it_would_wait_for() {
    let (mut ctx, _runner) = machine(&[process(41, "git")]);
    over(&ctx, "update").await;
    let heard = Arc::new(Heard::default());
    ctx.dry_run = true;
    let ctx = ctx.with_narrator(Arc::clone(&heard) as Arc<_>);

    assert!(claimed(&ctx, "up").await.is_ok());

    assert_eq!(
        heard.said(),
        [
            "an operation on this stack (update) was stopped, and this may still run of it: git \
             (process 41) — what this rehearses would wait for it to end"
        ]
    );
}

#[tokio::test]
async fn what_was_stopped_outside_an_operation_is_not_left_by_the_next_one() {
    let docker = process(41, "docker");
    let (ctx, runner) = machine(std::slice::from_ref(&docker));
    let looking = crate::ports::process::Stopped::default();
    let _check = runner.under(&looking);
    let named = std::slice::from_ref(&docker);
    assert_eq!(looking.left(), named, "a check stopped nothing");
    assert_eq!(runner.standing(&looking.left()).await, [docker]);

    over(&ctx, "up").await;

    assert!(left_running(&ctx).await.is_empty());
    assert!(ctx
        .seams
        .filesystem
        .read(&PathBuf::from("/config/lifecycle.lock"))
        .await
        .is_none());
}

#[tokio::test]
async fn a_rehearsal_beside_a_claim_that_names_only_what_has_ended_says_nothing() {
    let (mut ctx, runner) = machine(&[process(41, "git")]);
    over(&ctx, "update").await;
    runner.all_ended();
    let heard = Arc::new(Heard::default());
    ctx.dry_run = true;
    let ctx = ctx.with_narrator(Arc::clone(&heard) as Arc<_>);

    assert!(claimed(&ctx, "up").await.is_ok());

    assert!(heard.said().is_empty(), "{:?}", heard.said());
}

#[tokio::test]
async fn what_the_claim_could_not_be_made_to_name_is_said() {
    let (ctx, _runner) = machine(&[process(41, "git")]);
    let heard = Arc::new(Heard::default());
    let files = Arc::new(Remembering::default());
    let ctx = ctx
        .with_filesystem(Arc::clone(&files) as Arc<_>)
        .with_narrator(Arc::clone(&heard) as Arc<_>);

    let claim = claimed(&ctx, "update").await;
    assert!(claim.is_ok());
    if let Ok(claim) = claim {
        let _worked = claim.working(&ctx);
        files.fill();
        released(claim).await;
    }

    let said = heard.said();
    assert!(
        said.iter()
            .any(|line| line.contains("git (process 41)") && line.contains("lifecycle.lock")),
        "{said:?}"
    );
}

/// Let go of `claim` where nothing runs that could give it back.
fn let_go(claim: Claim) {
    let elsewhere = std::thread::spawn(move || drop(claim));
    assert!(elsewhere.join().is_ok());
}

#[tokio::test]
async fn a_claim_nothing_gave_back_is_given_back_as_this_process_ends() {
    let _alone = ENDS.lock().await;
    let (ctx, _runner) = machine(&[]);
    let lock = PathBuf::from("/config/lifecycle.lock");
    let claim = claimed(&ctx, "up").await;
    assert!(claim.is_ok());
    let _ = claim.map(let_go);
    let files = &ctx.seams.filesystem;
    assert!(files.read(&lock).await.is_some(), "nobody gave it back");

    Claim::all_given_back().await;

    assert!(files.read(&lock).await.is_none());
}

#[tokio::test]
async fn a_claim_let_go_of_on_a_runtime_that_ends_is_owed_even_where_it_was_being_given_back() {
    let _alone = ENDS.lock().await;
    let (ctx, _runner) = machine(&[]);
    let files = Arc::new(Remembering::default());
    let ctx = ctx.with_filesystem(Arc::clone(&files) as Arc<_>);
    let lock = PathBuf::from("/config/lifecycle.lock");
    Claim::owed_on(&tokio::runtime::Handle::current());

    let dropped = claimed(&ctx, "up").await;
    assert!(dropped.is_ok());
    drop(dropped);
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    assert!(files.at(&lock).is_some(), "nothing here gives it back");
    Claim::all_given_back().await;
    assert!(files.at(&lock).is_none());

    let cut_off = claimed(&ctx, "up").await;
    assert!(cut_off.is_ok());
    if let Ok(claim) = cut_off {
        files.cut_off();
        released(claim).await;
    }
    assert!(files.at(&lock).is_some(), "the read was cut off");
    Claim::all_given_back().await;
    assert!(files.at(&lock).is_none());
}

/// Whether what the run had started may still run is said, on a machine that says it started
/// `at`, where the stack is taken from a run that is gone and held it since the second 1000.
async fn said_to_go_on(at: Option<u64>) -> bool {
    let (ctx, _runner) = machine(&[]);
    let heard = Arc::new(Heard::default());
    let ctx = ctx
        .with_narrator(Arc::clone(&heard) as Arc<_>)
        .with_running(Living::saying(&[Some(false)]))
        .with_started(Arc::new(Booted { at, power: None }));
    let theirs = format!("{}\n1000\nup", std::process::id().wrapping_add(1));
    let lock = PathBuf::from("/config/lifecycle.lock");
    ctx.seams.filesystem.write(&lock, &theirs).await;

    assert!(claimed(&ctx, "down").await.is_ok());

    let said = heard.said().join(" / ");
    assert!(said.contains("taking the stack"), "{said}");
    said.contains("What it had started may still run")
}

/// A run that was killed stopped nothing, so whoever takes its stack is told; a machine that
/// restarted since runs nothing of it any more.
#[tokio::test]
async fn what_a_run_that_has_gone_had_started_is_said_to_go_on_unless_the_machine_restarted() {
    assert!(said_to_go_on(Some(999)).await);
    assert!(said_to_go_on(Some(1_000)).await);
    assert!(said_to_go_on(None).await, "a machine that does not say");
    assert!(!said_to_go_on(Some(1_001)).await);
}
