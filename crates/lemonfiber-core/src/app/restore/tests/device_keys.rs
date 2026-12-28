//! What a restore does to the device keys registered under the password it puts back.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::super::landing::overwritten;
use super::super::refusals::astray;
use super::super::refused::Refused;
use super::super::{run, Consent};
use super::{holding_a_device_key, kept, pixel_stands};
use crate::app::fixtures::{FakeArchive, CURRENT};
use crate::app::Ctx;
use crate::backup::SCHEMA;
use crate::error::codes::restore::NOT_RESTORED;

/// What `ctx`'s operator was told a restore did to the device keys.
fn told_of_the_restore(ctx: &Ctx) -> bool {
    crate::app::outbox::load(ctx)
        .history()
        .into_iter()
        .any(|alert| alert.meaning.contains("backup was restored"))
}

#[tokio::test]
async fn a_restore_that_lands_revokes_every_device_key_and_says_why() {
    let vault = Arc::new(FakeArchive::holding(CURRENT, SCHEMA));
    let (ctx, device_keys) = holding_a_device_key("restore-device-keys", "/srv/media", &vault);
    assert!(pixel_stands(&device_keys));
    let restoration = run(&ctx, &kept(), false, &Consent::Standing).await;
    assert!(restoration.is_ok_and(|said| said.done.is_some()));
    assert!(!pixel_stands(&device_keys));
    assert!(told_of_the_restore(&ctx));
}

/// A restore that could neither be finished nor put back may have put any part of the backup
/// in place, so no device key stands after it.
#[tokio::test]
async fn a_restore_that_left_something_overwritten_revokes_every_device_key() {
    let vault = Arc::new(FakeArchive::holding(CURRENT, SCHEMA));
    let (ctx, device_keys) =
        holding_a_device_key("restore-device-keys-astray", "/srv/media", &vault);
    let Some(archives) = ctx.archives.as_ref() else {
        unreachable!("the run keeps its archives somewhere")
    };
    let left = [(
        PathBuf::from("/s/sonarr.replaced"),
        PathBuf::from("/s/sonarr"),
    )];
    let why = std::io::Error::other("read-only");
    let refused = Refused {
        problem: Box::new(astray(Path::new("/s/radarr"), &why, &left)),
        overwrote: true,
    };

    let problem = overwritten(&ctx, &archives.paths, None, refused).await;

    assert_eq!(problem.code, NOT_RESTORED);
    let said = problem.detail.unwrap_or_default();
    assert!(
        said.contains("/s/sonarr.replaced belongs at /s/sonarr"),
        "{said}"
    );
    assert!(!pixel_stands(&device_keys));
    assert!(told_of_the_restore(&ctx));
}

#[tokio::test]
async fn a_restore_whose_device_keys_could_not_be_revoked_does_not_answer_as_landed() {
    let vault = Arc::new(FakeArchive::holding(CURRENT, SCHEMA));
    let (ctx, device_keys) =
        holding_a_device_key("restore-device-keys-unwritable", "/srv/media", &vault);
    assert!(std::fs::remove_file(&device_keys).is_ok());
    assert!(std::fs::create_dir_all(&device_keys).is_ok());
    let restoration = run(&ctx, &kept(), false, &Consent::Standing).await;
    assert!(restoration.is_err());
}

#[tokio::test]
async fn a_restore_whose_journal_cannot_be_written_still_revokes_every_device_key() {
    let vault = Arc::new(FakeArchive::holding(CURRENT, SCHEMA));
    let (ctx, device_keys) =
        holding_a_device_key("restore-device-keys-journal", "/srv/media", &vault);
    let journal = device_keys.with_file_name(crate::config::paths::JOURNAL);
    let _ = std::fs::remove_file(&journal);
    assert!(std::fs::create_dir_all(&journal).is_ok());
    let restoration = run(&ctx, &kept(), false, &Consent::Standing).await;
    assert!(restoration.is_err());
    assert!(!pixel_stands(&device_keys));
    assert!(told_of_the_restore(&ctx));
}
