//! Each act that copies or replaces the services' files, and the stack it holds meanwhile.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::machine::Living;
use lemonfiber_fixtures::remembering::Remembering;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::Reporting;

use crate::app::engine::{claimed, released, LOCKFILE};
use crate::app::fixtures::{keeping, FakeArchive};
use crate::app::restore::{self, Consent, Kept};
use crate::app::Ctx;
use crate::backup::run::{backup, existing};
use crate::backup::SCHEMA;
use crate::config::Settings;
use crate::error::codes::backup::STILL_RUNNING;
use crate::error::codes::life::ALREADY_WORKING;
use crate::error::Code;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::filesystem::FileSystem;
use crate::ports::machine::Running;
use crate::ports::Narrator;

/// The settings file of the machine this test drives.
fn settings() -> PathBuf {
    Scratch::of_this_test().path().join(".env")
}

/// Where the stack is held, given the settings above.
fn lock() -> PathBuf {
    settings().with_file_name(LOCKFILE)
}

/// A run whose services are `lifecycle`, keeping its lock in `files`, saying what it waits
/// for to `heard` and keeping its archives through `vault`.
fn machine(
    files: &Arc<Remembering>,
    heard: &Arc<Heard>,
    vault: &Arc<FakeArchive>,
    lifecycle: Lifecycle,
) -> Ctx {
    let ctx = crate::test_support::a_context()
        .engine(Arc::new(Reporting::holding(
            &["sonarr"],
            lifecycle,
            Health::None,
        )))
        .filesystem(Arc::clone(files) as Arc<dyn FileSystem>)
        .settings(Settings {
            env_file: Some(settings()),
            ..Settings::default()
        })
        .holding(Scratch::of_this_test())
        .build()
        .with_narrator(Arc::clone(heard) as Arc<dyn Narrator>);
    keeping(ctx, vault)
}

/// Each act there is, by its name and what it was refused with.
async fn each(ctx: &Ctx) -> [(&'static str, Option<Code>); 3] {
    let code = |refused: Option<Box<crate::error::Problem>>| refused.map(|problem| problem.code);
    let trees = ["/srv/theirs/sonarr".to_owned()];
    [
        ("a backup", code(backup(ctx, None).await.err())),
        (
            "an adoption's backup",
            code(existing(ctx, "media", &trees).await.err()),
        ),
        (
            "a restore",
            code(
                restore::run(
                    ctx,
                    &Kept::Named("lemonfiber-one.tar.gz".to_owned()),
                    false,
                    (&Consent::Standing, None),
                )
                .await
                .err(),
            ),
        ),
    ]
}

#[tokio::test(start_paused = true)]
async fn an_act_on_the_services_files_asks_for_the_stack_before_it_asks_whether_it_stands_still() {
    let files = Arc::new(Remembering::default());
    let heard = Arc::new(Heard::default());
    let vault = Arc::new(FakeArchive::holding(env!("CARGO_PKG_VERSION"), SCHEMA));
    let ctx = machine(&files, &heard, &vault, Lifecycle::Running);
    let up = claimed(&ctx, "up").await;

    for (act, refused) in each(&ctx).await {
        assert_eq!(refused, Some(ALREADY_WORKING), "{act}");
    }

    if let Ok(up) = up {
        released(up).await;
    }
    assert!(vault.writes().is_empty());
    assert!(vault.extractions().is_empty());
    let refused = backup(&ctx, None).await.err();
    assert_eq!(refused.map(|problem| problem.code), Some(STILL_RUNNING));
    assert_eq!(
        files.at(&lock()),
        None,
        "a refused act gives the stack back"
    );
}

#[tokio::test(start_paused = true)]
async fn a_backup_waits_for_a_start_that_is_working_and_is_taken_after_it() {
    let files = Arc::new(Remembering::default());
    let heard = Arc::new(Heard::default());
    let vault = Arc::new(FakeArchive::roomy());
    let ctx = machine(&files, &heard, &vault, Lifecycle::Exited);
    let up = claimed(&ctx, "up").await;

    let (taken, ()) = tokio::join!(backup(&ctx, None), async {
        tokio::time::sleep(Duration::from_secs(30)).await;
        assert!(vault.writes().is_empty(), "nothing is copied meanwhile");
        if let Ok(up) = up {
            released(up).await;
        }
    });

    assert!(taken.is_ok(), "{taken:?}");
    assert_eq!(vault.writes().len(), 1);
    assert_eq!(files.at(&lock()), None);
}

#[tokio::test(start_paused = true)]
async fn a_backup_takes_the_stack_from_a_run_that_was_killed_holding_it() {
    let files = Arc::new(Remembering::default());
    let heard = Arc::new(Heard::default());
    let vault = Arc::new(FakeArchive::roomy());
    let gone = std::process::id().wrapping_add(1);
    files
        .write(&lock(), &format!("{gone}\n1789428749\nup"))
        .await;
    let ctx = machine(&files, &heard, &vault, Lifecycle::Exited)
        .with_running(Living::saying(&[Some(false)]) as Arc<dyn Running>);

    let started = tokio::time::Instant::now();
    let taken = backup(&ctx, None).await;

    assert!(taken.is_ok(), "{taken:?}");
    assert_eq!(started.elapsed(), Duration::ZERO, "without waiting");
    assert!(heard.said().join(" ").contains("no longer running"));
    assert_eq!(files.at(&lock()), None);
}

#[tokio::test]
async fn a_rehearsed_backup_holds_nothing_and_says_that_another_run_is_working() {
    let files = Arc::new(Remembering::default());
    let heard = Arc::new(Heard::default());
    let vault = Arc::new(FakeArchive::roomy());
    let other = format!("{}\n1789428749\nup", std::process::id().wrapping_add(1));
    files.write(&lock(), &other).await;
    let ctx = machine(&files, &heard, &vault, Lifecycle::Exited).rehearsing();

    let rehearsed = backup(&ctx, None).await;

    assert!(rehearsed.is_ok_and(|report| report.rehearsed));
    assert!(vault.writes().is_empty());
    assert_eq!(files.at(&lock()).as_deref(), Some(other.as_str()));
    let said = heard.said().join(" ");
    assert!(
        said.contains("another lemonfiber run is working on this stack (up)"),
        "{said}"
    );
}

#[tokio::test]
async fn an_act_whose_stack_was_taken_by_force_does_not_give_the_others_back() {
    let files = Arc::new(Remembering::default());
    let heard = Arc::new(Heard::default());
    let vault = Arc::new(FakeArchive::roomy());
    let ctx = machine(&files, &heard, &vault, Lifecycle::Exited);
    let ours = claimed(&ctx, "backup").await;
    let theirs = "7\n1789428749\nup";
    files.write(&lock(), theirs).await;

    if let Ok(ours) = ours {
        released(ours).await;
    }

    assert_eq!(files.at(&lock()).as_deref(), Some(theirs));
}
