//! The key the core made for a service of a plugin opens nothing once the plugin is off this
//! machine, its install undone, or it is at a version without that service, while the key of
//! another plugin goes on opening its own door.

use lemonfiber_fixtures::ports::Chance;

use super::speaking::{adapting, speaking};
use super::*;
use crate::app::putting_back::undo;
use crate::automations::metrics_query;
use crate::config::paths::{METRICS_RENDERER, NOTIFY_EVENTS};
use crate::instant::Instant;
use crate::journal::Change;
use crate::notify::events::{intake, minted, Event, Happened};
use crate::ports::digest::sha256;

/// The service of the plugin that tells the core what happened.
const TELLING: &str = "komga-adapter";

/// The renderer's key, minted for another plugin's service.
const DRAWING: &str = "a-key-minted-for-the-renderer-alone";

/// A machine the plugin is installed on, the core having made its service a key, which it
/// answers, and another plugin's renderer one of its own.
async fn installed(name: &str) -> (Ctx, String) {
    let ctx = adapting(
        name,
        &[(TELLING, "127.0.0.1", 8080)],
        r#"["media.serve@1"]"#,
    )
    .with_random(Arc::new(Chance::cycling()));
    assert_eq!(
        counted(installing(&ctx, &source(name, &speaking())).await),
        Some(1)
    );
    let drawn = serde_json::json!({
        "schema": 1,
        "written_by": "0.1.0",
        "key": sha256(DRAWING),
        "of": "grafana-adapter",
    });
    assert!(std::fs::write(beside(&ctx, METRICS_RENDERER), drawn.to_string()).is_ok());
    let key = minted(&ctx, TELLING).unwrap_or_default();
    assert!(tells(&ctx, &key).await && draws(&ctx));
    (ctx, key)
}

/// Where the core keeps `file`.
fn beside(ctx: &Ctx, file: &str) -> PathBuf {
    crate::app::targets::beside_env(ctx, file).unwrap_or_default()
}

/// Whether `key` tells the core what happened.
async fn tells(ctx: &Ctx, key: &str) -> bool {
    let event = Event {
        event: Happened::Added,
        reference: None,
        name: "Dune".to_owned(),
        reason: None,
        cleared: false,
    };
    intake(ctx, key, &event, None).await.is_ok()
}

/// Whether the renderer's key reads what it draws.
fn draws(ctx: &Ctx) -> bool {
    metrics_query::holds(ctx, DRAWING)
}

/// Every file beneath `at` that holds `words`.
fn naming(at: &Path, words: &str) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(at).into_iter().flatten().flatten();
    entries
        .flat_map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                return naming(&path, words);
            }
            let held = std::fs::read(&path).unwrap_or_default();
            let holds = String::from_utf8_lossy(&held).contains(words);
            holds.then_some(path).into_iter().collect()
        })
        .collect()
}

/// When the last change the journal holds that is one `of` was made.
fn last(ctx: &Ctx, of: fn(&Change) -> bool) -> Option<Instant> {
    let paths = crate::app::targets::layout(ctx)?;
    let journal = crate::app::recover::journal_at(&paths.journal()).ok()?;
    let found = journal.changes().iter().rev().find(|change| of(change));
    found.map(|change| change.at)
}

#[tokio::test(start_paused = true)]
async fn a_removed_plugins_key_opens_nothing_and_installing_it_again_makes_another() {
    let name = "keyless-removed";
    let (ctx, key) = installed(name).await;

    assert!(removal(removing(&ctx, "komga").await).is_some_and(|one| one.removed));

    assert!(!tells(&ctx, &key).await);
    assert!(draws(&ctx), "another plugin's key stopped with it");

    assert_eq!(
        counted(installing(&ctx, &source(name, &speaking())).await),
        Some(1)
    );
    assert!(!tells(&ctx, &key).await, "the old key came back");
    let again = minted(&ctx, TELLING).unwrap_or_default();
    assert_ne!(again, key);
    assert!(tells(&ctx, &again).await && !tells(&ctx, &key).await);
}

#[tokio::test(start_paused = true)]
async fn a_removal_leaves_the_old_key_in_no_file_its_undo_could_bring_it_back_from() {
    let (ctx, key) = installed("keyless-returned").await;
    assert!(removal(removing(&ctx, "komga").await).is_some_and(|one| one.removed));
    let kept = beside(&ctx, "");
    assert_eq!(naming(&kept, &sha256(DRAWING)).len(), 1);
    for gone in [key.clone(), sha256(&key)] {
        assert_eq!(naming(&kept, &gone), Vec::<PathBuf>::new());
    }

    let undone = undo(&ctx, last(&ctx, |_| true)).await;

    assert!(!tells(&ctx, &key).await, "{undone:?}");
    assert!(draws(&ctx));
}

#[tokio::test(start_paused = true)]
async fn a_removal_that_cannot_take_a_key_away_takes_nothing_away() {
    let (mut ctx, _) = installed("keyless-unread").await;
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = runner.clone();
    assert!(std::fs::write(beside(&ctx, NOTIFY_EVENTS), "{").is_ok());

    let refused = removing(&ctx, "komga").await.err();

    assert!(
        refused.as_ref().is_some_and(|problem| {
            problem.meaning.contains(TELLING)
                && problem.meaning.contains("may still open")
                && !problem.remedies.is_empty()
        }),
        "{refused:?}"
    );
    assert!(!runner.ran("rm"));
    assert_eq!(counted(reading(&ctx).await), Some(1));
}

#[tokio::test(start_paused = true)]
async fn an_undone_installs_key_opens_nothing() {
    let (ctx, key) = installed("keyless-undone").await;
    let made = last(&ctx, |change| {
        matches!(change.kind, crate::journal::Kind::Made { .. })
    });
    assert!(made.is_some(), "the install journalled nothing it made");

    let undone = undo(&ctx, made).await;

    assert!(undone.is_ok(), "{undone:?}");
    assert!(!tells(&ctx, &key).await);
    assert!(draws(&ctx));
}

#[tokio::test(start_paused = true)]
async fn an_update_to_a_version_without_the_service_stops_its_key() {
    let (ctx, key) = installed("keyless-updated").await;

    let done = update(updating(&ctx, &source("keyless-updated-next", &next())).await);

    assert_eq!(done.map(|one| one.install.recorded), Some(true));
    assert!(!tells(&ctx, &key).await);
    assert!(draws(&ctx));
}

#[tokio::test(start_paused = true)]
async fn an_update_put_back_once_its_key_went_says_that_a_seed_makes_another() {
    let (ctx, key) = installed("keyless-put-back").await;
    let register = record_of(&ctx);
    let locked = unrewritable(&register);

    let failed = update(updating(&ctx, &source("keyless-put-back-next", &next())).await);

    let _ = std::fs::remove_dir_all(staging_of(&register));
    assert!(locked);
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert!(!tells(&ctx, &key).await);
    let noted = failed
        .and_then(|one| one.install.reversed)
        .map(|back| back.noted)
        .unwrap_or_default();
    assert!(
        noted
            .iter()
            .any(|one| one.target == TELLING && one.because.contains("lemonfiber seed")),
        "{noted:?}"
    );
}
