use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::remembering::Remembering;

use super::{claimed, released, LOCKFILE, TURN};
use crate::app::Ctx;
use crate::ports::FileSystem;

/// The settings the contexts here keep.
const SETTINGS: &str = "/tmp/lemonfiber-going-test/.env";

/// Where a claim goes beside them.
fn lockfile() -> PathBuf {
    PathBuf::from(SETTINGS).with_file_name(LOCKFILE)
}

/// A context keeping its settings beside a claim in `files`.
fn ctx(files: &Arc<Remembering>) -> Ctx {
    let mut ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(PathBuf::from(SETTINGS)),
            ..crate::config::Settings::default()
        })
        .build();
    ctx.seams.filesystem = Arc::clone(files) as Arc<dyn FileSystem>;
    ctx
}

/// An operation that goes on finishing steps keeps nobody out: whoever waits is still there
/// when it is done, long after a run that says nothing would have been given up on.
#[tokio::test(start_paused = true)]
async fn nobody_is_turned_away_while_the_operation_in_the_way_finishes_steps() {
    let files = Arc::new(Remembering::default());
    let ctx = ctx(&files);
    let first = claimed(&ctx, "seed").await;
    let first = first.unwrap_or_else(|why| unreachable!("nothing holds it: {why:?}"));
    let seeding = ctx.holding(&first);

    let (second, ()) = tokio::join!(claimed(&ctx, "down"), async {
        for _ in 0..3 {
            seeding
                .step(tokio::time::sleep(
                    TURN.saturating_sub(Duration::from_secs(10)),
                ))
                .await;
        }
        released(first).await;
    });

    assert!(second.is_ok(), "{:?}", second.err());
}

/// One that hangs is given up on as long after its last step as after its start, however much
/// time passes beside it.
#[tokio::test(start_paused = true)]
async fn an_operation_that_finishes_no_step_any_more_is_given_up_on() {
    let files = Arc::new(Remembering::default());
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let ctx = ctx(&files).with_narrator(heard.clone() as Arc<dyn crate::ports::Narrator>);
    let first = claimed(&ctx, "seed").await;
    let first = first.unwrap_or_else(|why| unreachable!("nothing holds it: {why:?}"));
    let seeding = ctx.holding(&first);
    let began = tokio::time::Instant::now();

    let (second, ()) = tokio::join!(claimed(&ctx, "down"), async {
        seeding
            .step(tokio::time::sleep(Duration::from_secs(60)))
            .await;
    });

    assert!(
        matches!(heard.waited().as_slice(), [Some(_), None]),
        "one turned away waits no more: {:?}",
        heard.waited()
    );

    assert_eq!(
        second.err().map(|why| why.code),
        Some(crate::app::ALREADY_WORKING)
    );
    let waited = began.elapsed();
    assert!(
        waited >= TURN.saturating_add(Duration::from_secs(60))
            && waited < TURN.saturating_add(Duration::from_secs(62)),
        "{waited:?}"
    );
    released(first).await;
    assert_eq!(
        files.at(&lockfile()),
        None,
        "it gives back what it wrote last"
    );
}

/// A step finished after the stack was taken away from an operation writes over nobody's
/// claim.
#[tokio::test]
async fn a_step_finished_after_the_claim_was_taken_away_leaves_the_other_ones() {
    let files = Arc::new(Remembering::default());
    let ctx = ctx(&files);
    let first = claimed(&ctx, "seed").await;
    let first = first.unwrap_or_else(|why| unreachable!("nothing holds it: {why:?}"));
    files.put(&lockfile(), "1\n1\nup");

    ctx.holding(&first).went_on().await;
    released(first).await;

    assert_eq!(files.at(&lockfile()).as_deref(), Some("1\n1\nup"));
}

/// Whoever waits is told what for as it begins to, and that it waits no more once the stack is
/// its own; one that never waits is told neither.
#[tokio::test(start_paused = true)]
async fn what_is_waited_for_is_noted_and_taken_back() {
    let files = Arc::new(Remembering::default());
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let ctx = ctx(&files).with_narrator(heard.clone() as Arc<dyn crate::ports::Narrator>);
    let first = claimed(&ctx, "seed").await;
    let first = first.unwrap_or_else(|why| unreachable!("nothing holds it: {why:?}"));
    assert!(heard.waited().is_empty());

    let (second, ()) = tokio::join!(claimed(&ctx, "down"), async {
        tokio::time::sleep(Duration::from_secs(3)).await;
        released(first).await;
    });

    assert!(second.is_ok());
    let waited = heard.waited();
    assert!(
        matches!(waited.as_slice(), [Some(what), None] if what.contains("(seed)")),
        "{waited:?}"
    );
}

/// What an operation that holds the stack carries out is part of it, and never waits for it.
#[tokio::test(start_paused = true)]
async fn an_operation_within_one_that_holds_the_stack_does_not_wait_for_it() {
    let files = Arc::new(Remembering::default());
    let ctx = ctx(&files);
    let first = claimed(&ctx, "reset").await;
    let first = first.unwrap_or_else(|why| unreachable!("nothing holds it: {why:?}"));
    let began = tokio::time::Instant::now();

    let within = claimed(&ctx.holding(&first), "plugin install").await;

    assert_eq!(began.elapsed(), Duration::ZERO);
    if let Ok(within) = within {
        released(within).await;
    }
    assert!(files.at(&lockfile()).is_some(), "the stack is still held");
    released(first).await;
    assert_eq!(files.at(&lockfile()), None);
}
