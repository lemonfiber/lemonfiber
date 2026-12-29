//! What a restore does to the device keys registered under the password it puts back.

use std::sync::Arc;

use lemonfiber_fixtures::ports::Chance;
use lemonfiber_fixtures::scratch::Scratch;

use super::super::{run, Consent};
use super::{holding_a_device_key, kept, pixel_stands};
use crate::app::fixtures::{FakeArchive, CURRENT};
use crate::app::Ctx;
use crate::backup::SCHEMA;
use crate::error::codes::config::CONFIG_NOT_WRITTEN;
use crate::instant::Instant;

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
    let restoration = run(&ctx, &kept(), false, (&Consent::Standing, None)).await;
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

    let restoration = run(&ctx, &kept(), false, (&Consent::Standing, None)).await;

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

    let restoration = run(&ctx, &kept(), false, (&Consent::Standing, None)).await;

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
    let restoration = run(&ctx, &kept(), false, (&Consent::Standing, None)).await;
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
    let restoration = run(&ctx, &kept(), false, (&Consent::Standing, None)).await;
    assert!(restoration.is_err());
    assert!(!pixel_stands(&device_keys));
    assert!(told_of_the_restore(&ctx));
}

/// The text of a file of keys holding one claim nobody collected.
fn a_claim_uncollected() -> String {
    let Some(claim) = crate::keys::Claim::mint(&Chance::turning(4)) else {
        unreachable!("no randomness")
    };
    let waiting = crate::keys::Record::claimed(
        "ha",
        crate::keys::Scope::Read,
        crate::keys::Purpose::Other,
        &claim,
        Instant::from_seconds(1500),
        Instant::from_seconds(1),
        crate::keys::Minter::Operator,
    );
    let scratch = Scratch::named("restore-a-claim");
    let at = scratch.path().join(crate::keys::FILE);
    let kept = crate::keys::Kept {
        keys: vec![waiting],
    };
    assert!(kept.keep(&at).is_ok());
    std::fs::read_to_string(at).unwrap_or_default()
}

/// A backup whose keys do not read replaces nothing, and one whose claim could not be journaled
/// as revoked is back and says so.
#[tokio::test]
async fn keys_of_a_backup_that_do_not_read_or_cannot_be_journaled_are_said() {
    let holding = |keys: String| {
        Arc::new(FakeArchive {
            keys: Some(keys),
            ..FakeArchive::holding(CURRENT, SCHEMA)
        })
    };
    let vault = holding("{".to_owned());
    let (ctx, device_keys) = holding_a_device_key("restore-keys-unread", "/srv/media", &vault);
    assert!(run(&ctx, &kept(), false, (&Consent::Standing, None))
        .await
        .is_err());
    assert!(pixel_stands(&device_keys));

    let vault = holding(a_claim_uncollected());
    let (ctx, device_keys) = holding_a_device_key("restore-keys-told", "/srv/media", &vault);
    let journal = device_keys.with_file_name(crate::config::paths::JOURNAL);
    let _ = std::fs::remove_file(&journal);
    assert!(std::fs::create_dir_all(&journal).is_ok());

    let refused = run(&ctx, &kept(), false, (&Consent::Standing, None))
        .await
        .err();

    let detail = refused
        .and_then(|problem| problem.detail)
        .unwrap_or_default();
    assert!(detail.contains("the journal does not name"), "{detail}");
    assert!(device_keys.with_file_name(crate::keys::FILE).exists());
}
