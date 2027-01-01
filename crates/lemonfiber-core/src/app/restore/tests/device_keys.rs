//! What a restore does to the device keys registered under the password it puts back.

use std::sync::Arc;

use super::super::{Consent, run};
use super::{holding_a_device_key, kept, pixel_stands};
use crate::app::Ctx;
use crate::app::fixtures::{CURRENT, FakeArchive};
use crate::archive::Fault;
use crate::backup::SCHEMA;
use crate::error::codes::restore::{NOT_REPOINTED, NOT_RESTORED};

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

#[tokio::test]
async fn a_restore_whose_unpacking_fails_part_way_still_revokes_every_device_key() {
    let vault = Arc::new(FakeArchive {
        extract: Err(Fault::new("disk full").once_committed()),
        ..FakeArchive::holding(CURRENT, SCHEMA)
    });
    let (ctx, device_keys) =
        holding_a_device_key("restore-device-keys-unpacking", "/srv/media", &vault);
    let refusal = run(&ctx, &kept(), false, &Consent::Standing)
        .await
        .err()
        .map(|problem| problem.code);
    assert_eq!(refusal, Some(NOT_RESTORED));
    assert!(!pixel_stands(&device_keys));
    assert!(told_of_the_restore(&ctx));
}

#[tokio::test]
async fn a_restore_whose_settings_could_not_be_re_pointed_still_revokes_every_device_key() {
    let vault = Arc::new(FakeArchive::holding(CURRENT, SCHEMA));
    let (ctx, device_keys) =
        holding_a_device_key("restore-device-keys-repoint", "/mnt/library", &vault);
    let _ = std::fs::remove_file(device_keys.with_file_name(".env"));
    assert!(std::fs::create_dir_all(device_keys.with_file_name(".env")).is_ok());
    let refusal = run(&ctx, &kept(), true, &Consent::Standing)
        .await
        .err()
        .map(|problem| problem.code);
    assert_eq!(refusal, Some(NOT_REPOINTED));
    assert!(!pixel_stands(&device_keys));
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
