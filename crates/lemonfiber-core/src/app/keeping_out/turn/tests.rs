use super::{turn, AGAIN, LOCK, LOOKS};
use crate::app::Ctx;
use crate::config::paths::RUN_LOCKS;

/// A machine keeping its configuration in a directory of its own.
fn machine(name: &str) -> (Ctx, std::path::PathBuf) {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(name);
    let config = scratch.path().to_path_buf();
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(config.join(".env")),
            ..crate::config::Settings::default()
        })
        .holding(scratch)
        .build();
    (ctx, config)
}

#[tokio::test(start_paused = true)]
async fn a_second_run_waits_for_the_first_and_says_so_where_it_never_ends() {
    let (ctx, _) = machine("turn-taken");
    let first = turn(&ctx).await;
    assert!(first.is_ok(), "{first:?}");

    let began = tokio::time::Instant::now();
    let second = turn(&ctx).await.err().unwrap_or_default();
    assert!(second.contains("another run of lemonfiber"), "{second}");
    assert_eq!(began.elapsed(), AGAIN * LOOKS);
    assert!(turn(&ctx.clone().rehearsing()).await.is_ok());

    drop(first);
    assert!(turn(&ctx).await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn a_lock_that_cannot_be_written_is_said_and_not_waited_out() {
    let (ctx, config) = machine("turn-unwritable");
    assert!(std::fs::create_dir_all(config.join(RUN_LOCKS).join(LOCK)).is_ok());

    let began = tokio::time::Instant::now();
    let refused = turn(&ctx).await.err().unwrap_or_default();

    assert!(refused.contains("cannot be written"), "{refused}");
    assert!(began.elapsed() < AGAIN * LOOKS);
}
