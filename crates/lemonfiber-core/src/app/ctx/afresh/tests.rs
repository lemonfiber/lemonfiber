use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::scratch::Scratch;

use crate::app::ctx::Wakes;
use crate::app::{dispatch, Command, Ctx};
use crate::config::paths::{Paths, SECRETS, SETTINGS};
use crate::config::{Surroundings, DATA_ROOT_KEY, OFFLINE_KEY};
use crate::error::codes::config::CONFIG_UNREADABLE;
use crate::test_support::a_context;

/// A run started on a machine nobody has set up, and where it keeps its files.
fn unset(named: &str) -> (Scratch, Paths, Ctx) {
    let scratch = Scratch::named(&format!("afresh-{named}"));
    let dir = scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let paths = Paths::rooted(&dir.join("config"), &dir.join("data"));
    let _ = std::fs::create_dir_all(paths.config_dir());
    let mut ctx = a_context().build().surrounded_by(Surroundings {
        paths: Some(paths.clone()),
        ..Surroundings::default()
    });
    ctx.settings.env_file = Some(paths.env_file());
    (scratch, paths, ctx)
}

/// Write `line` as the whole of the environment file beneath `paths`.
fn written(paths: &Paths, line: &str) {
    assert!(std::fs::write(paths.env_file(), format!("{line}\n")).is_ok());
}

/// The data location a command begun now is carried out against.
async fn root(ctx: &Ctx) -> Option<PathBuf> {
    ctx.as_it_stands(true)
        .await
        .ok()?
        .settings
        .data_root
        .clone()
}

/// Leave the file at `path` there, and nothing a read of it can answer.
fn unreadable(path: &Path) {
    let _ = std::fs::remove_file(path);
    assert!(std::fs::create_dir_all(path).is_ok());
}

#[tokio::test]
async fn a_command_reads_what_was_written_since_the_run_started() {
    let (_held, paths, ctx) = unset("written");
    assert_eq!(root(&ctx).await, None);

    written(&paths, &format!("{DATA_ROOT_KEY}=/srv/media"));

    assert_eq!(root(&ctx).await, Some(PathBuf::from("/srv/media")));
    assert_eq!(ctx.settings.data_root, None, "the run itself is unchanged");
}

#[tokio::test]
async fn a_credential_is_proved_over_what_may_be_reached_now() {
    let (_held, paths, ctx) = unset("reaching");
    let before = ctx.as_it_stands(true).await.ok();
    assert!(before.is_some_and(|now| Arc::ptr_eq(&now.validator, &ctx.validator)));

    written(&paths, &format!("{OFFLINE_KEY}=true"));

    let after = ctx.as_it_stands(true).await.ok();
    assert!(
        after.is_some_and(|now| now.settings.reaching != ctx.settings.reaching
            && !Arc::ptr_eq(&now.validator, &ctx.validator))
    );
}

#[tokio::test]
async fn a_context_told_of_no_place_to_read_them_keeps_the_settings_it_holds() {
    let mut ctx = a_context().build();
    ctx.settings.data_root = Some(PathBuf::from("/srv/held"));

    assert_eq!(root(&ctx).await, Some(PathBuf::from("/srv/held")));
}

/// A command is carried out against one reading: what another writes while it goes on is
/// the next one's.
#[tokio::test]
async fn a_command_goes_by_one_reading_however_long_it_takes() {
    let (_held, paths, ctx) = unset("one-reading");
    written(&paths, &format!("{DATA_ROOT_KEY}=/srv/first"));
    let going = ctx.as_it_stands(true).await.ok();

    written(&paths, &format!("{DATA_ROOT_KEY}=/srv/second"));

    assert_eq!(root(&ctx).await, Some(PathBuf::from("/srv/second")));
    assert_eq!(
        going.and_then(|now| now.settings.data_root.clone()),
        Some(PathBuf::from("/srv/first"))
    );
}

/// Each file the settings are kept in, there and not to be read, refuses the command with
/// that reason: neither what the run held nor what an unset machine has stands in for it.
#[tokio::test]
async fn a_command_is_refused_where_its_settings_cannot_be_read() {
    for name in [".env", SETTINGS, SECRETS] {
        let (_held, paths, mut ctx) = unset(&format!("refused-{}", name.trim_matches('.')));
        ctx.settings.data_root = Some(PathBuf::from("/srv/held"));
        let file = paths.env_file().with_file_name(name);
        unreadable(&file);

        let refused = dispatch(Command::Version, &ctx).await.err();

        assert!(
            refused
                .as_ref()
                .is_some_and(|problem| problem.code == CONFIG_UNREADABLE
                    && problem.summary.contains(&file.display().to_string())),
            "{name}: {refused:?}"
        );
    }
}

/// How often `job` said that its wakes are left out, over its first wake and the next.
async fn left_out<T>(
    heard: &Heard,
    every: std::time::Duration,
    job: impl std::future::Future<Output = T>,
) -> usize {
    let before = heard.said().len();
    assert!(
        tokio::time::timeout(every + every / 2, job).await.is_err(),
        "the job goes on"
    );
    heard.said()[before..]
        .iter()
        .filter(|line| line.starts_with(LEFT_OUT))
        .count()
}

/// How a wake left out is said.
const LEFT_OUT: &str = "nothing is done at a wake until this is put right: Your settings";

/// Every job that goes on reads the settings at each of its wakes, does nothing at the ones
/// it cannot read them for, and says so once.
#[tokio::test(start_paused = true)]
async fn a_job_that_goes_on_reads_its_settings_at_every_wake() {
    let (_held, paths, mut ctx) = unset("jobs");
    unreadable(&paths.env_file());
    let heard = Arc::new(Heard::default());
    ctx.narrator = heard.clone();

    let every = crate::app::upkeep::WAKING;
    let upkeep = crate::app::upkeep::upkeep(&ctx, every);
    assert_eq!(left_out(&heard, every, upkeep).await, 1);

    let scraping = crate::automations::metrics::answered(
        &ctx,
        crate::automations::metrics::MetricsAction::Scrape,
    );
    let every = crate::automations::metrics::WAKE;
    assert_eq!(left_out(&heard, every, scraping).await, 1);

    let recording = crate::automations::playback::answered(
        &ctx,
        crate::automations::playback::PlaybackStatsAction::Record,
    );
    let every = crate::automations::playback::WAKE;
    assert_eq!(left_out(&heard, every, recording).await, 1);
}

/// A wake left out is said once while its reason stands, and again where it comes back
/// after a wake that was not.
#[tokio::test]
async fn a_wake_left_out_is_said_once_for_as_long_as_it_lasts() {
    let (_held, paths, mut ctx) = unset("said-once");
    let heard = Arc::new(Heard::default());
    ctx.narrator = heard.clone();
    let said = || {
        heard
            .said()
            .iter()
            .filter(|line| line.starts_with(LEFT_OUT))
            .count()
    };
    let mut wakes = Wakes::of(&ctx, crate::app::watcher::covering::UPKEEP).await;
    assert!(wakes.next().await.is_some());

    unreadable(&paths.env_file());
    assert!(wakes.next().await.is_none());
    assert!(wakes.next().await.is_none());
    assert_eq!(said(), 1);

    assert!(std::fs::remove_dir(paths.env_file()).is_ok());
    assert!(wakes.next().await.is_some());
    unreadable(&paths.env_file());
    assert!(wakes.next().await.is_none());
    assert_eq!(said(), 2);
}

/// A seed over a secret store that cannot be read is refused before it asks a service
/// anything, so no password it holds is taken for one nobody recorded.
#[tokio::test]
async fn a_seed_over_a_secret_store_nobody_can_read_asks_no_service_anything() {
    let (_held, paths, ctx) = unset("seeding");
    let asked = lemonfiber_fixtures::http::Fake::silent();
    let ctx = ctx.with_http(asked.clone());
    unreadable(&paths.env_file().with_file_name(SECRETS));

    let refused = dispatch(Command::Seed, &ctx).await.err();

    assert!(
        refused.as_ref().is_some_and(
            |problem| problem.code == CONFIG_UNREADABLE && problem.summary.contains(SECRETS)
        ),
        "{refused:?}"
    );
    assert!(asked.requests().is_empty());
}
