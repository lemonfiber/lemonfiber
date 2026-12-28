//! What a restore does to the device keys registered under the password it puts back.

use std::sync::Arc;

use super::super::{run, Consent};
use super::{holding_a_device_key, kept, pixel_stands};
use crate::app::fixtures::{FakeArchive, CURRENT};
use crate::app::Ctx;
use crate::backup::SCHEMA;
use crate::error::codes::config::CONFIG_NOT_WRITTEN;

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

/// The device keys are revoked in the copy alone, so one that never takes its place revokes
/// none and tells of none.
#[tokio::test]
async fn a_restore_that_is_put_back_leaves_every_device_key_standing() {
    let mut vault = FakeArchive::holding(CURRENT, SCHEMA);
    vault.unplaced = true;
    let vault = Arc::new(vault);
    let (ctx, device_keys) = holding_a_device_key("restore-device-keys-back", "/srv/media", &vault);

    let restoration = run(&ctx, &kept(), false, &Consent::Standing).await;

    assert_eq!(
        restoration.err().map(|problem| problem.code),
        Some(CONFIG_NOT_WRITTEN)
    );
    assert!(pixel_stands(&device_keys));
    assert!(!told_of_the_restore(&ctx));
}

/// An archive of one service holds none of lemonfiber's own files, and no device key stands
/// after it is put back all the same.
#[tokio::test]
async fn a_restore_of_one_service_revokes_every_device_key_too() {
    let vault = Arc::new(FakeArchive::of_service("sonarr"));
    let (ctx, device_keys) = holding_a_device_key("restore-device-keys-one", "/srv/media", &vault);

    let restoration = run(&ctx, &kept(), false, &Consent::Standing).await;

    assert!(restoration.is_ok(), "{restoration:?}");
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
