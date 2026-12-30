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

/// Leave the file at `path` there again, reading as holding nothing.
fn readable(path: &Path) {
    let _ = std::fs::remove_dir(path);
    assert!(std::fs::write(path, "").is_ok());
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

/// How often `job` said that its wakes are left out, where the settings beneath `paths`
/// can be read at its first wake and no longer at the next.
async fn left_out<T>(
    heard: &Heard,
    paths: &Paths,
    every: std::time::Duration,
    job: impl std::future::Future<Output = T>,
) -> usize {
    readable(&paths.env_file());
    let mut job = std::pin::pin!(job);
    let first = tokio::time::timeout(every / 2, &mut job).await;
    assert!(first.is_err(), "the job goes on");
    let before = heard.said().len();
    assert!(!heard.said().iter().any(|line| line.starts_with(LEFT_OUT)));

    unreadable(&paths.env_file());
    let next = tokio::time::timeout(every, &mut job).await;
    assert!(next.is_err(), "the job goes on");
    heard
        .said()
        .iter()
        .skip(before)
        .filter(|line| line.starts_with(LEFT_OUT))
        .count()
}

/// How a wake left out is said.
const LEFT_OUT: &str = "nothing is done at a wake until this is put right: Your settings";

/// The context of a job, and what it says.
fn telling(ctx: &Ctx) -> (Arc<Heard>, Ctx) {
    let heard = Arc::new(Heard::default());
    let mut ctx = ctx.clone();
    ctx.narrator = heard.clone();
    (heard, ctx)
}

/// Every job that goes on reads the settings at each of its wakes, not only at its first,
/// and leaves out the ones it cannot read them for.
#[tokio::test(start_paused = true)]
async fn a_job_that_goes_on_reads_its_settings_at_every_wake() {
    use crate::automations::{metrics, playback, MetricsAction, PlaybackStatsAction};
    let (_held, paths, ctx) = unset("jobs");

    let (heard, at) = telling(&ctx);
    let every = crate::app::upkeep::WAKING;
    let upkeep = crate::app::upkeep::upkeep(&at, every);
    assert_eq!(left_out(&heard, &paths, every, upkeep).await, 1);
    let once = crate::app::upkeep::upkeep(&ctx.clone().rehearsing(), every).await;
    assert!(once.rehearsed, "a rehearsal looks once and goes no further");

    let (heard, at) = telling(&ctx);
    let scraping = metrics::answered(&at, MetricsAction::Scrape);
    assert_eq!(left_out(&heard, &paths, metrics::WAKE, scraping).await, 1);

    let (heard, at) = telling(&ctx);
    let recording = playback::answered(&at, PlaybackStatsAction::Record);
    assert_eq!(left_out(&heard, &paths, playback::WAKE, recording).await, 1);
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

    readable(&paths.env_file());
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

/// Settings this run has found are not taken for settings nobody made once they are gone,
/// each file of them on its own and the directory they are kept in.
#[tokio::test]
async fn settings_that_are_gone_are_not_those_of_a_machine_nobody_set_up() {
    for name in [".env", SETTINGS, SECRETS] {
        let (_held, paths, ctx) = unset(&format!("gone-{}", name.trim_matches('.')));
        written(&paths, &format!("{DATA_ROOT_KEY}=/srv/media"));
        assert_eq!(root(&ctx).await, Some(PathBuf::from("/srv/media")));
        let file = paths.env_file().with_file_name(name);
        assert!(file.exists() || std::fs::write(&file, "{}").is_ok());
        let _ = ctx.as_it_stands(true).await;

        assert!(std::fs::remove_file(&file).is_ok());
        let refused = dispatch(Command::Version, &ctx).await.err();

        assert!(
            refused
                .as_ref()
                .is_some_and(|problem| problem.code == CONFIG_UNREADABLE
                    && problem.summary.contains("no longer there")
                    && problem.summary.contains(&file.display().to_string())),
            "{name}: {refused:?}"
        );
        assert!(!file.exists(), "nothing is written in its place");
    }
}

/// A run that goes on without its settings goes by them again once they are back.
#[tokio::test]
async fn settings_that_come_back_are_gone_by_again() {
    let (held, paths, ctx) = unset("back");
    written(&paths, &format!("{DATA_ROOT_KEY}=/srv/media"));
    assert_eq!(root(&ctx).await, Some(PathBuf::from("/srv/media")));

    let aside = held.join("aside");
    assert!(std::fs::rename(paths.config_dir(), &aside).is_ok());
    assert!(ctx.as_it_stands(true).await.is_err());
    assert!(!paths.config_dir().exists(), "nothing is made in its place");

    assert!(std::fs::rename(&aside, paths.config_dir()).is_ok());
    assert_eq!(root(&ctx).await, Some(PathBuf::from("/srv/media")));
}

/// Settings the run itself removed are those of a machine nobody has set up from then on.
#[tokio::test]
async fn settings_this_run_removed_leave_a_machine_nobody_set_up() {
    let (_held, paths, ctx) = unset("removed");
    written(&paths, &format!("{DATA_ROOT_KEY}=/srv/media"));
    assert_eq!(root(&ctx).await, Some(PathBuf::from("/srv/media")));

    assert!(std::fs::remove_dir_all(paths.config_dir()).is_ok());
    ctx.unset();

    assert!(ctx.as_it_stands(false).await.is_ok());
    assert_eq!(root(&ctx).await, None);
}

/// Settings that never answer are given up in time, with what does not happen meanwhile; ones
/// that answer late are waited for without a word of an error, and either wait is said once.
#[tokio::test]
async fn settings_are_waited_for_in_words_and_given_up_in_time() {
    use std::time::Duration;

    let env = Path::new("/kept/.env");
    let within = Some(Duration::from_secs(6));
    let slowly = |seconds| move || std::thread::sleep(Duration::from_millis(seconds));

    let heard = Heard::default();
    let soon = Ctx::answering(Some(env), &heard, within, slowly(0)).await;
    assert!(soon.is_ok());
    assert!(heard.said().is_empty());

    let late = Ctx::answering(Some(env), &heard, within, slowly(5_300)).await;
    assert!(late.is_ok());
    assert_eq!(heard.said(), [super::WAITING]);

    let heard = Heard::default();
    let never = Ctx::answering(Some(env), &heard, within, slowly(7_000)).await;
    let refused = never.err().map(|problem| (problem.code, problem.detail));
    let detail = Some(super::MEANWHILE.to_owned());
    assert_eq!(refused, Some((CONFIG_UNREADABLE, detail)));
    assert_eq!(heard.said(), [super::WAITING]);

    let heard = Heard::default();
    let begun = Ctx::answering(Some(env), &heard, None, slowly(7_000)).await;
    assert!(begun.is_ok());
    let said = heard.said();
    assert!(matches!(said.as_slice(), [one] if one.contains("begins once they do")));
}

/// **What a job does at a wake is asked by the job itself**, and what a command does is not.
#[tokio::test]
async fn a_wake_is_asked_by_the_job_itself() {
    let (_scratch, _paths, ctx) = unset("asked-by-itself");
    let mut wakes = Wakes::of(&ctx, crate::app::watcher::covering::PLAYBACK).await;

    let woken = wakes.next().await;

    assert!(woken.is_some_and(|now| now.asker.is_nobody()));
    assert!(ctx.at_a_wake().await.is_ok_and(|now| now.asker.is_nobody()));
    assert!(ctx
        .as_it_stands(true)
        .await
        .is_ok_and(|now| !now.asker.is_nobody()));
}
