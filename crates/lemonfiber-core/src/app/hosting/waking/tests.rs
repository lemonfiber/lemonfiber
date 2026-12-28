use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::machine::Woken;
use lemonfiber_fixtures::ports::Following;
use lemonfiber_fixtures::scratch::Scratch;

use super::{forget, place, read, reason, Kept, Waking, EVERY, UNSAID};
use crate::app::watcher::covering::{Job, GUARD, METRICS};
use crate::app::Ctx;
use crate::error::codes::config::CONFIG_UNREADABLE;
use crate::error::codes::Declared;
use crate::error::{Code, Problem, Remedy};
use crate::test_support::{a_context, Holds as _};

/// Why a wake came to nothing, and another reason.
const DOWN: &str = "It was down.";
const FULL: &str = "It was full.";

/// A machine set up and awake for a hundred seconds, keeping its records in a directory of
/// its own, whose clock follows the runtime's.
fn machine(named: &str) -> Ctx {
    let scratch = Scratch::new(&format!("waking-{named}"));
    let mut ctx = a_context().build().with_started(Arc::new(Woken {
        at: Some(1),
        awake: Some(100),
        away: Ok(0),
    }));
    ctx.seams.clock = Following::started();
    let env = scratch.join(".env");
    assert!(std::fs::write(&env, "").is_ok());
    ctx.settings.env_file = Some(env);
    ctx.holding(scratch)
}

/// What `job` keeps.
fn kept(ctx: &Ctx, job: Job) -> Kept {
    read(ctx, job).unwrap_or_default()
}

/// When `job` last completed a wake, by what it keeps.
fn completed(ctx: &Ctx) -> Option<u64> {
    kept(ctx, METRICS).completed.map(|one| one.at.seconds())
}

#[tokio::test(start_paused = true)]
async fn a_run_keeps_when_it_began_and_the_first_wake_it_completes() {
    let ctx = machine("first");
    let began = ctx.seconds();
    let mut run = Waking::begun(&ctx, METRICS).await;
    let started = kept(&ctx, METRICS).started;
    assert_eq!(started.map(|one| one.at.seconds()), Some(began));
    assert_eq!(started.and_then(|one| one.awake), Some(100));
    assert_eq!(completed(&ctx), None);

    tokio::time::sleep(Duration::from_secs(30)).await;
    run.completed(&ctx).await;
    assert_eq!(completed(&ctx), Some(began + 30));
    assert_eq!(kept(&ctx, GUARD), Kept::default(), "each job keeps its own");
}

#[tokio::test(start_paused = true)]
async fn a_wake_that_says_nothing_new_is_written_once_in_five_minutes() {
    let ctx = machine("seldom");
    let mut run = Waking::begun(&ctx, METRICS).await;
    run.completed(&ctx).await;
    let first = completed(&ctx);

    tokio::time::sleep(EVERY / 2).await;
    run.completed(&ctx).await;
    assert_eq!(completed(&ctx), first);

    tokio::time::sleep(EVERY / 2).await;
    run.completed(&ctx).await;
    assert_eq!(completed(&ctx), first.map(|at| at + EVERY.as_secs()));
}

#[tokio::test(start_paused = true)]
async fn a_wake_that_came_to_nothing_is_kept_beside_the_last_completed_one_until_one_does() {
    let ctx = machine("missed");
    let mut run = Waking::begun(&ctx, METRICS).await;
    run.completed(&ctx).await;
    let last = completed(&ctx);
    let missed = || kept(&ctx, METRICS).missed.map(|one| one.why);

    tokio::time::sleep(Duration::from_secs(30)).await;
    run.missed(DOWN).await;
    assert_eq!(missed().as_deref(), Some(DOWN));
    assert_eq!(completed(&ctx), last, "it completed nothing");
    let at = kept(&ctx, METRICS).missed.map(|one| one.at);

    tokio::time::sleep(Duration::from_secs(30)).await;
    run.missed(DOWN).await;
    assert_eq!(kept(&ctx, METRICS).missed.map(|one| one.at), at);
    run.missed(FULL).await;
    assert_eq!(missed().as_deref(), Some(FULL));

    run.completed(&ctx).await;
    assert_eq!(missed(), None);
    assert_eq!(completed(&ctx), last.map(|at| at + 60));
}

#[tokio::test(start_paused = true)]
async fn a_new_run_keeps_when_the_last_one_woke_and_not_how_long_the_machine_was_awake_then() {
    let ctx = machine("again");
    Waking::begun(&ctx, METRICS).await.completed(&ctx).await;
    let last = completed(&ctx);

    tokio::time::sleep(Duration::from_secs(30)).await;
    let _again = Waking::begun(&ctx, METRICS).await;

    assert_eq!(completed(&ctx), last);
    assert_eq!(
        kept(&ctx, METRICS).completed.and_then(|one| one.awake),
        None
    );
}

#[tokio::test]
async fn a_record_cut_short_is_refused_as_a_reading_and_begun_afresh_by_the_job() {
    let ctx = machine("damaged");
    drop(Waking::begun(&ctx, METRICS).await);
    let at = place(&ctx, METRICS).unwrap_or_default();
    assert!(std::fs::write(&at, "{\"started\":{\"at\":17").is_ok());
    assert!(read(&ctx, METRICS).is_err());

    drop(Waking::begun(&ctx, METRICS).await);
    assert!(kept(&ctx, METRICS).started.is_some());

    forget(&ctx, METRICS);
    assert!(!at.exists());
}

#[tokio::test]
async fn a_rehearsal_and_a_machine_with_nothing_configured_keep_nothing() {
    let rehearsing = machine("rehearsed").rehearsing();
    Waking::begun(&rehearsing, METRICS)
        .await
        .completed(&rehearsing)
        .await;
    assert_eq!(read(&rehearsing, METRICS).ok(), Some(Kept::default()));

    let bare = a_context().build();
    Waking::begun(&bare, METRICS).await.missed(DOWN).await;
    assert_eq!(place(&bare, METRICS), None);
    forget(&bare, METRICS);
}

#[tokio::test(start_paused = true)]
async fn settings_that_are_gone_are_not_put_back_empty_by_what_a_job_keeps() {
    let mut ctx = machine("gone");
    let settings = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name("settings"))
        .unwrap_or_default();
    ctx.settings.env_file = Some(settings.join(".env"));

    let mut run = Waking::begun(&ctx, METRICS).await;
    run.missed(DOWN).await;
    assert!(!settings.exists());

    assert!(std::fs::create_dir(&settings).is_ok());
    assert!(std::fs::write(settings.join(".env"), "").is_ok());
    let back = ctx.seconds();
    run.completed(&ctx).await;
    assert_eq!(completed(&ctx), Some(back));
    assert_eq!(kept(&ctx, METRICS).missed, None);
}

/// A removal that leaves the backups in the directory the settings were in finds nothing of
/// a job beside them, neither of the one going on nor of one the machine starts again.
#[tokio::test(start_paused = true)]
async fn a_job_going_on_after_a_removal_leaves_nothing_beside_what_the_removal_left() {
    let ctx = machine("removed");
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let settings = env.parent().map(Path::to_path_buf).unwrap_or_default();
    assert!(std::fs::create_dir(settings.join("backups")).is_ok());
    let left = || -> Vec<String> {
        std::fs::read_dir(&settings)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect()
    };
    let mut run = Waking::begun(&ctx, METRICS).await;
    run.completed(&ctx).await;
    assert_eq!(left().len(), 3, "{:?}", left());

    assert!(std::fs::remove_file(&env).is_ok());
    run.missed(DOWN).await;
    assert_eq!(left(), vec!["backups".to_owned()]);

    drop(Waking::begun(&ctx, METRICS).await);
    assert_eq!(left(), vec!["backups".to_owned()]);
}

#[tokio::test]
async fn a_job_taken_back_leaves_what_another_keeps() {
    let ctx = machine("beside");
    drop(Waking::begun(&ctx, METRICS).await);
    drop(Waking::begun(&ctx, GUARD).await);

    forget(&ctx, METRICS);
    assert_eq!(kept(&ctx, METRICS), Kept::default());
    assert!(kept(&ctx, GUARD).started.is_some());
}

/// What a failure says of this house stays out of what is kept.
#[test]
fn a_reason_holds_nothing_a_failure_said_of_the_house() {
    let said = "http://10.0.0.2:8989/?apikey=5ebe2294 would not answer Ana";
    let failed = |code| Problem::new(code, said, said, Remedy::new(said)).with_detail(said);

    let kept = reason(&failed(CONFIG_UNREADABLE));

    assert_eq!(
        Some(kept),
        CONFIG_UNREADABLE.declaration().map(Declared::meaning)
    );
    for word in ["apikey", "5ebe2294", "10.0.0.2", "Ana"] {
        assert!(!kept.contains(word), "{kept}");
    }
    assert_eq!(reason(&failed(Code::new("NOWHERE-1"))), UNSAID);
}
