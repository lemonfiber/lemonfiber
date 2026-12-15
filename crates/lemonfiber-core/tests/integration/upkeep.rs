//! The hourly upkeep, through the dispatcher: what a wake keeps, and that a rehearsed
//! one looks once and keeps nothing.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_core::app::upkeep::UpkeepReport;
use lemonfiber_core::app::{dispatch, Command, Ctx, Outcome};
use lemonfiber_core::config::Settings;
use lemonfiber_core::outbound::RELEASE_LIST;
use lemonfiber_core::ports::http::Http;
use lemonfiber_core::ports::FileSystem;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::ports::Stopped;
use lemonfiber_fixtures::program::Program;
use lemonfiber_fixtures::remembering::Remembering;

/// A moment far enough from the epoch that a day can be subtracted from it.
const NOW: u64 = 1_700_000_000;

/// Longer than one wake and shorter than two.
const AN_HOUR_AND_A_HALF: Duration = Duration::from_secs(5_400);

/// Where the update check keeps what it read.
fn record() -> PathBuf {
    PathBuf::from("/home/sam/.config/lemonfiber/updates.json")
}

/// A machine whose release list names one newer version.
fn ctx(files: Arc<dyn FileSystem>, http: &Arc<Fake>) -> Ctx {
    lemonfiber_testing::a_live_context()
        .clock(Stopped::at(NOW))
        .filesystem(files)
        .over(lemonfiber_testing::nowhere())
        .settings(Settings {
            program: Some(PathBuf::from("/opt/lemonfiber/lemonfiber")),
            home: Some(PathBuf::from("/home/sam")),
            env_file: Some(PathBuf::from("/home/sam/.config/lemonfiber/.env")),
            ..Settings::default()
        })
        .build()
        .with_http(Arc::clone(http) as Arc<dyn Http>)
}

/// A release list holding one published release, newer than this build.
fn released() -> Arc<Fake> {
    Fake::always(Answer::reply(
        200,
        r#"[{"tag_name":"v0.99.0","draft":false}]"#,
    ))
}

#[tokio::test]
async fn a_rehearsed_wake_looks_once_and_keeps_nothing() {
    let files = Program::ordinary().shared();
    let http = released();

    let answered = dispatch(
        Command::Upkeep,
        &ctx(Arc::clone(&files) as Arc<dyn FileSystem>, &http).rehearsing(),
    )
    .await;

    let UpkeepReport {
        line,
        unread,
        update,
        rehearsed,
    } = match answered {
        Ok(Outcome::Upkeep(report)) => report,
        other => unreachable!("a wake answers with what it learned: {other:?}"),
    };
    assert!(rehearsed);
    assert_eq!(update.offered.as_deref(), Some("0.99.0"));
    assert_ne!(line.is_some(), unread.is_some());
    assert!(files.written().is_empty(), "{:?}", files.written());
}

#[tokio::test(start_paused = true)]
async fn a_wake_keeps_what_it_read_and_nothing_ends_the_run() {
    let files = Arc::new(Remembering::default());
    let http = released();
    let ctx = ctx(Arc::clone(&files) as Arc<dyn FileSystem>, &http);

    let ran = tokio::time::timeout(AN_HOUR_AND_A_HALF, dispatch(Command::Upkeep, &ctx)).await;

    assert!(ran.is_err(), "the run was still waking when it was stopped");
    let checked = http
        .requests()
        .iter()
        .filter(|asked| asked.url.starts_with(RELEASE_LIST))
        .count();
    assert_eq!(checked, 1, "the check is not due again today");
    assert!(files.at(&record()).is_some(), "the wake kept what it read");
}
