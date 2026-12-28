//! A wake carries an id, and only the phone it went to confirms it.

use std::path::{Path, PathBuf};

use super::{confirmed, sent};
use crate::alert::Notification;
use crate::alert::Outside;
use crate::app::Ctx;
use crate::config::Settings;
use crate::error::codes::notify::NO_SUCH_WAKE;
use crate::instant::Instant;
use crate::model::DeliveryOutcome;
use crate::push::{Kept, Record, Said};

fn record(name: &str, owner: Option<&str>) -> Record {
    Record {
        name: name.to_owned(),
        endpoint: "https://push.example/a".to_owned(),
        p256dh: String::new(),
        auth: String::new(),
        registered: Instant::EPOCH,
        owing: Vec::new(),
        owner: owner.map(str::to_owned),
        wakes: Vec::new(),
        last: None,
        failures: Vec::new(),
        proven: None,
        said: Vec::new(),
    }
}

fn said(id: &str, at: u64) -> Said {
    Said {
        id: id.to_owned(),
        title: "lemonfiber".to_owned(),
        says: Outside::written("Something stopped"),
        at,
    }
}

fn machine(name: &str) -> (Ctx, PathBuf) {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named(name);
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(dir.join("config"));
    let ctx = crate::test_support::a_context()
        .holding(dir_scratch)
        .settings(Settings {
            env_file: Some(dir.join("config").join(".env")),
            stack_dir: Some(dir.join("data").join("stack")),
            ..Settings::default()
        })
        .build();
    let path = crate::push::run::kept_at(&ctx).unwrap_or_default();
    let _ = crate::settings::kept::changed(&path, &mut |kept: &mut Kept| {
        kept.endpoints = vec![record("operator", None), record("ada-phone", Some("ada"))];
        Ok(())
    });
    (ctx, path)
}

fn endpoint(path: &Path, name: &str) -> Option<Record> {
    crate::push::run::read_kept(path)
        .ok()?
        .endpoints
        .into_iter()
        .find(|one| one.name == name)
}

#[test]
fn a_wake_taken_waits_for_its_phone_and_one_refused_is_a_failure_kept() {
    let (_ctx, path) = machine("push-wakes-sent");

    sent(&path, "ada-phone", &said("w1", 10), &DeliveryOutcome::Sent);
    sent(
        &path,
        "operator",
        &said("w2", 11),
        &DeliveryOutcome::Failed("410".to_owned()),
    );

    let ada = endpoint(&path, "ada-phone");
    assert_eq!(
        ada.as_ref().map(|one| one.wakes.clone()),
        Some(vec!["w1".to_owned()])
    );
    assert_eq!(
        ada.and_then(|one| one.last).map(|last| last.kind),
        Some(Notification::Ready)
    );
    let operator = endpoint(&path, "operator");
    assert_eq!(operator.as_ref().map(|one| one.failures.len()), Some(1));
    assert!(operator.is_some_and(|one| one.wakes.is_empty()));
}

#[test]
fn only_whoever_registered_the_phone_confirms_its_wake_and_only_once() {
    let (ctx, path) = machine("push-wakes-confirmed");
    sent(&path, "ada-phone", &said("w1", 10), &DeliveryOutcome::Sent);

    let stranger = confirmed(&ctx, "ada-phone", "w1", Some("bo"));
    let operator = confirmed(&ctx, "ada-phone", "w1", None);
    let unknown = confirmed(&ctx, "ada-phone", "w9", Some("ada"));
    let own = confirmed(&ctx, "ada-phone", "w1", Some("ada"));
    let again = confirmed(&ctx, "ada-phone", "w1", Some("ada"));

    for refused in [stranger, operator, unknown, again] {
        assert_eq!(
            refused.err().map(|problem| problem.code),
            Some(NO_SUCH_WAKE)
        );
    }
    assert!(own.is_ok());
    let ada = endpoint(&path, "ada-phone");
    assert!(ada.as_ref().is_some_and(|one| one.proven.is_some()));
    assert_eq!(
        ada.and_then(|one| one.last).map(|last| last.outcome),
        Some(DeliveryOutcome::Confirmed)
    );
}

#[test]
fn a_wake_to_a_phone_no_longer_registered_is_written_nowhere() {
    let (_ctx, path) = machine("push-wakes-gone");
    let before = std::fs::read_to_string(&path).unwrap_or_default();

    sent(&path, "pixel", &said("w1", 10), &DeliveryOutcome::Sent);

    assert_eq!(std::fs::read_to_string(&path).unwrap_or_default(), before);
}

#[test]
fn a_rehearsed_confirmation_keeps_nothing_and_an_unreadable_record_refuses_one() {
    let (ctx, path) = machine("push-wakes-rehearsed");
    sent(&path, "ada-phone", &said("w1", 10), &DeliveryOutcome::Sent);

    let rehearsed = confirmed(&ctx.clone().rehearsing(), "ada-phone", "w1", Some("ada"));

    assert!(rehearsed.is_ok_and(|listing| listing.rehearsed));
    assert!(
        endpoint(&path, "ada-phone").is_some_and(|one| one.proven.is_none() && one.wakes == ["w1"])
    );
    assert!(std::fs::write(&path, "{ not a record").is_ok());
    for ctx in [ctx.clone(), ctx.rehearsing()] {
        assert!(confirmed(&ctx, "ada-phone", "w1", Some("ada")).is_err());
    }
    let nowhere = crate::test_support::a_context().build();
    assert!(confirmed(&nowhere, "ada-phone", "w1", None).is_err());
}

/// Every wake id is drawn from sixteen random bytes, so no wake secret enumerates one.
#[test]
fn a_wake_id_is_drawn_from_a_hundred_and_twenty_eight_bits() {
    use base64::Engine as _;
    let (ctx, _) = machine("push-woken-id");
    let id = super::fresh(&ctx).unwrap_or_default();
    let drawn = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(&id);
    assert_eq!(drawn.map(|bytes| bytes.len()).ok(), Some(16), "{id}");
}
