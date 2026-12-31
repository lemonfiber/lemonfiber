use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::remembering::Remembering;

use super::going::APART;
use super::{claimed, released, Claim, LOCKFILE, TURN};
use crate::app::Ctx;
use crate::ports::{FileSystem, Narrator};

/// The settings the contexts here keep.
const SETTINGS: &str = "/tmp/lemonfiber-going-test/.env";

/// How long a slow write takes.
const WRITES_IN: Duration = Duration::from_secs(1);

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

/// The stack claimed for `doing`, which nothing holds.
async fn taken(ctx: &Ctx, doing: &str) -> Claim {
    let claim = claimed(ctx, doing).await;
    claim.unwrap_or_else(|why| unreachable!("nothing holds it: {why:?}"))
}

/// The claim of this process on the stack for `doing`, `steps` steps on.
fn claim_of(doing: &str, steps: u32) -> String {
    format!("{}\n1\n{doing}\nstep {steps}", std::process::id())
}

/// An operation that goes on finishing steps keeps nobody out: whoever waits is still there
/// when it is done, long after a run that says nothing would have been given up on.
#[tokio::test(start_paused = true)]
async fn nobody_is_turned_away_while_the_operation_in_the_way_finishes_steps() {
    let files = Arc::new(Remembering::default());
    let ctx = ctx(&files);
    let first = taken(&ctx, "seed").await;
    let seeding = first.working(&ctx);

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
    let heard = Arc::new(Heard::default());
    let ctx = ctx(&files).with_narrator(heard.clone() as Arc<dyn Narrator>);
    let first = taken(&ctx, "seed").await;
    let seeding = first.working(&ctx);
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
    let first = taken(&ctx, "seed").await;
    files.put(&lockfile(), "1\n1\nup");

    first.working(&ctx).went_on().await;
    released(first).await;

    assert_eq!(files.at(&lockfile()).as_deref(), Some("1\n1\nup"));
}

/// Whoever waits is told what for as it begins to, and that it waits no more once the stack is
/// its own; one that never waits is told neither.
#[tokio::test(start_paused = true)]
async fn what_is_waited_for_is_noted_and_taken_back() {
    let files = Arc::new(Remembering::default());
    let heard = Arc::new(Heard::default());
    let ctx = ctx(&files).with_narrator(heard.clone() as Arc<dyn Narrator>);
    let first = taken(&ctx, "seed").await;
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
    let first = taken(&ctx, "reset").await;
    let began = tokio::time::Instant::now();

    let within = claimed(&first.working(&ctx), "plugin install").await;

    assert_eq!(began.elapsed(), Duration::ZERO);
    if let Ok(within) = within {
        released(within).await;
    }
    assert!(files.at(&lockfile()).is_some(), "the stack is still held");
    released(first).await;
    assert_eq!(files.at(&lockfile()), None);
}

/// What outlives the operation it was handed to is part of it no more, and waits as anybody
/// else does.
#[tokio::test(start_paused = true)]
async fn work_that_outlives_the_operation_it_was_part_of_claims_the_stack_itself() {
    let files = Arc::new(Remembering::default());
    let ctx = ctx(&files);
    let first = taken(&ctx, "reset").await;
    let within = first.working(&ctx);
    released(first).await;
    assert_eq!(files.at(&lockfile()), None);

    let later = taken(&within, "plugin install").await;

    let claim = files.at(&lockfile()).unwrap_or_default();
    assert!(claim.ends_with("plugin install"), "{claim}");
    released(later).await;
}

/// Whoever waits behind one operation and then another is told of each, once.
#[tokio::test(start_paused = true)]
async fn each_operation_that_is_waited_for_is_named_once() {
    let files = Arc::new(Remembering::default());
    let heard = Arc::new(Heard::default());
    let ctx = ctx(&files).with_narrator(heard.clone() as Arc<dyn Narrator>);
    files.put(&lockfile(), &claim_of("backup", 0));

    let (turn, ()) = tokio::join!(claimed(&ctx, "down"), async {
        for steps in 1..4 {
            tokio::time::sleep(Duration::from_secs(20)).await;
            files.put(&lockfile(), &claim_of("backup", steps));
        }
        tokio::time::sleep(Duration::from_secs(20)).await;
        files.put(&lockfile(), &claim_of("seed", 0));
        tokio::time::sleep(Duration::from_secs(20)).await;
        files.remove(&lockfile()).await;
    });

    assert!(turn.is_ok(), "{:?}", turn.err());
    let waited = heard.waited();
    assert!(
        matches!(waited.as_slice(), [Some(one), Some(other), None]
            if one.contains("(backup)") && other.contains("(seed)")),
        "{waited:?}"
    );
}

/// A step whose writing was begun is written before the stack is given back, also where the
/// operation was cut off meanwhile: nothing puts a claim back that nobody holds.
#[tokio::test(start_paused = true)]
async fn an_operation_cut_off_as_it_says_a_step_leaves_no_claim() {
    let files = Arc::new(Remembering::default());
    let ctx = ctx(&files);
    let first = taken(&ctx, "seed").await;
    files.slow_down(WRITES_IN);
    let working = first.working(&ctx);
    let seeding = tokio::spawn(async move {
        working.step(tokio::time::sleep(APART)).await;
        drop(first);
    });
    tokio::time::sleep(APART.saturating_add(WRITES_IN / 2)).await;
    assert!(files.at(&lockfile()).is_some(), "it is held");

    seeding.abort();
    tokio::time::sleep(WRITES_IN.saturating_mul(4)).await;

    assert_eq!(files.at(&lockfile()), None);
}

/// Each line an operation says and each line of a pull is a step of it.
#[tokio::test(start_paused = true)]
async fn what_an_operation_says_is_a_step_it_finished() {
    let files = Arc::new(Remembering::default());
    let ctx = ctx(&files);
    let first = taken(&ctx, "up").await;
    let working = first.working(&ctx);
    let mut claims = vec![files.at(&lockfile())];

    tokio::time::sleep(APART).await;
    working.narrator.say("waiting for one service").await;
    claims.push(files.at(&lockfile()));
    working.narrator.pulled("at once after it").await;
    claims.push(files.at(&lockfile()));
    tokio::time::sleep(APART).await;
    working.narrator.pulled("a layer").await;
    claims.push(files.at(&lockfile()));

    let steps: Vec<Option<String>> = claims
        .into_iter()
        .map(|claim| claim?.lines().nth(3).map(str::to_owned))
        .collect();
    let said = |step: &str| Some(step.to_owned());
    assert_eq!(
        steps,
        [None, said("step 1"), said("step 1"), said("step 2")]
    );
    released(first).await;
    assert_eq!(files.at(&lockfile()), None);
}

/// What an operation says through its claim reaches whoever listens to the run it is part of,
/// and what is nobody's step says none.
#[tokio::test(start_paused = true)]
async fn whoever_listens_to_the_run_hears_all_an_operation_says() {
    let files = Arc::new(Remembering::default());
    let heard = Arc::new(Heard::default());
    let ctx = ctx(&files).with_narrator(heard.clone() as Arc<dyn Narrator>);
    let first = taken(&ctx, "up").await;
    let narrator = first.working(&ctx).narrator;
    let before = files.at(&lockfile());
    tokio::time::sleep(APART).await;

    narrator.waits(Some("a run on its schedule")).await;
    narrator.logs_opened().await;
    let line = crate::ports::docker::LogLine {
        service: "sonarr".to_owned(),
        stream: crate::ports::docker::Stream::Stdout,
        stamped: None,
        line: "a line".to_owned(),
    };
    narrator.logged(&line).await;
    let arrival = crate::ports::Arrival {
        member: "Ada",
        ask: "tv-1",
        title: "A series",
    };
    narrator.arrived(&arrival).await;
    narrator.removed("Ada").await;

    assert_eq!(heard.waited(), [Some("a run on its schedule".to_owned())]);
    assert_eq!(heard.arrivals().len(), 1);
    assert_eq!(heard.removals(), ["Ada"]);
    assert_eq!(heard.log_lines().len(), 1);
    assert_eq!(files.at(&lockfile()), before, "none of it is a step");
    narrator.say("one service answers").await;
    assert_eq!(heard.said(), ["one service answers"]);
    released(first).await;
}

/// Steps that cannot be written, as where the disk is full, leave the claim this operation's to
/// give back.
#[tokio::test(start_paused = true)]
async fn an_operation_whose_steps_cannot_be_written_gives_the_stack_back() {
    let files = Arc::new(Remembering::default());
    let ctx = ctx(&files);
    let first = taken(&ctx, "seed").await;
    let working = first.working(&ctx);
    let made = files.at(&lockfile());
    files.fill();

    for _ in 0..3 {
        working.step(tokio::time::sleep(APART)).await;
    }
    assert_eq!(files.at(&lockfile()), made);
    released(first).await;

    assert_eq!(files.at(&lockfile()), None);
}
