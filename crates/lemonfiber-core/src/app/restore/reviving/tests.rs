use std::path::{Path, PathBuf};

use lemonfiber_fixtures::ports::Chance;
use lemonfiber_fixtures::scratch::Scratch;

use super::Standing;
use crate::config::paths::{METRICS_RENDERER, NOTIFY_EVENTS};
use crate::instant::Instant;
use crate::keys::{Claim, Kept, Minter, Purpose, Record, Scope, Secret, FILE};
use crate::notify::events::Keyed;
use crate::ports::digest::sha256;

/// When the restore began.
const NOW: Instant = Instant::from_seconds(900);

/// When a key was revoked before it.
const THEN: Instant = Instant::from_seconds(500);

/// The secret `turns` turns into the randomness.
fn secret(turns: u8) -> Secret {
    Secret::mint(&Chance::turning(turns)).unwrap_or_else(|| unreachable!("no randomness"))
}

/// The key `name` of `secret`, revoked where `revoked`.
fn key(name: &str, secret: &Secret, revoked: Option<Instant>) -> Record {
    Record {
        revoked,
        ..Record::minted(
            name,
            Scope::Read,
            Purpose::Other,
            secret,
            Instant::from_seconds(1),
            Minter::Operator,
        )
    }
}

/// A configuration directory that stands and a staged copy of it a backup held, each holding the
/// keys given where any are, and a key of the core's at each door.
struct Restoring {
    _dir: Scratch,
    config: PathBuf,
    copy: PathBuf,
}

/// Write `keys` in `dir`, and the core's keys: `told` to tell it what happened with.
fn holding(dir: &Path, keys: Option<Vec<Record>>, told: &str) {
    assert!(std::fs::create_dir_all(dir).is_ok());
    if let Some(keys) = keys {
        assert!(Kept { keys }.keep(&dir.join(FILE)).is_ok());
    }
    let events = serde_json::json!({
        "schema": 1, "written_by": "0.1.0", "keys": { "sonarr-adapter": sha256(told) },
    });
    let metrics = serde_json::json!({
        "schema": 1, "written_by": "0.1.0", "key": sha256(told), "of": "grafana-adapter",
    });
    assert!(std::fs::write(dir.join(NOTIFY_EVENTS), events.to_string()).is_ok());
    assert!(std::fs::write(dir.join(METRICS_RENDERER), metrics.to_string()).is_ok());
}

fn restoring(name: &str, today: Option<Vec<Record>>, backup: Option<Vec<Record>>) -> Restoring {
    let dir = Scratch::new(name);
    let config = dir.join("config");
    let copy = config.join("restoring");
    holding(&config, today, "today's");
    holding(&copy, backup, "the backup's");
    Restoring {
        _dir: dir,
        config,
        copy,
    }
}

impl Restoring {
    async fn standing(&self) -> Standing {
        Standing::taken(&self.config, NOW)
            .await
            .unwrap_or_else(|refused| unreachable!("{refused:?}"))
    }

    fn staged(&self, standing: &Standing) -> Result<(), crate::archive::Fault> {
        standing
            .correcting
            .staged(&[(self.config.clone(), self.copy.clone())])
    }
}

/// Whether `secret` opens anything by the keys kept in `dir`.
fn opens(dir: &Path, secret: &Secret) -> bool {
    Kept::at(&dir.join(FILE)).is_ok_and(|kept| {
        kept.holding(secret.as_str())
            .is_some_and(|record| !record.is_revoked())
    })
}

/// How many keys the core's own two files hold in `dir`.
fn of_the_core(dir: &Path) -> Option<usize> {
    let told: Keyed = crate::settings::kept::read(&dir.join(NOTIFY_EVENTS)).ok()?;
    let text = std::fs::read_to_string(dir.join(METRICS_RENDERER)).ok()?;
    let drawn: serde_json::Value = serde_json::from_str(&text).ok()?;
    let drawing = drawn.get("key").is_some_and(serde_json::Value::is_string);
    Some(told.keys.len() + usize::from(drawing))
}

#[tokio::test]
async fn a_key_revoked_since_the_backup_opens_nothing_and_one_that_was_not_still_does() {
    let (gone, stays, reissued) = (secret(1), secret(2), secret(3));
    let restoring = restoring(
        "reviving-revoked",
        Some(vec![
            key("ha", &gone, Some(THEN)),
            key("mcp", &stays, None),
            key("ha", &reissued, None),
        ]),
        Some(vec![key("ha", &gone, None), key("mcp", &stays, None)]),
    );
    let standing = restoring.standing().await;

    assert!(restoring.staged(&standing).is_ok());

    assert!(!opens(&restoring.copy, &gone));
    assert!(opens(&restoring.copy, &stays));
    let kept = Kept::at(&restoring.copy.join(FILE)).unwrap_or_default();
    assert_eq!(kept.keys.first().and_then(|one| one.revoked), Some(THEN));
}

#[tokio::test]
async fn a_name_given_out_again_keeps_the_key_the_backup_holds_under_it() {
    let (gone, again) = (secret(1), secret(2));
    let restoring = restoring(
        "reviving-renamed",
        Some(vec![key("ha", &gone, Some(THEN)), key("ha", &again, None)]),
        Some(vec![key("ha", &gone, Some(THEN)), key("ha", &again, None)]),
    );
    let standing = restoring.standing().await;

    assert!(restoring.staged(&standing).is_ok());

    assert!(opens(&restoring.copy, &again));
    assert!(!opens(&restoring.copy, &gone));
}

#[tokio::test]
async fn a_revoked_key_the_backup_never_held_stays_on_the_record() {
    let (gone, stays) = (secret(1), secret(2));
    let restoring = restoring(
        "reviving-kept",
        Some(vec![key("ha", &gone, Some(THEN))]),
        Some(vec![key("mcp", &stays, None)]),
    );
    let standing = restoring.standing().await;

    assert!(restoring.staged(&standing).is_ok());

    let kept = Kept::at(&restoring.copy.join(FILE)).unwrap_or_default();
    assert_eq!(
        kept.holding(gone.as_str()).and_then(|one| one.revoked),
        Some(THEN)
    );
    assert_eq!(kept.keys.len(), 2);
}

#[tokio::test]
async fn a_claim_the_backup_holds_uncollected_comes_back_revoked() {
    let Some(claim) = Claim::mint(&Chance::turning(4)) else {
        unreachable!("no randomness")
    };
    let waiting = Record::claimed(
        "ha",
        Scope::Read,
        Purpose::Other,
        &claim,
        Instant::from_seconds(1500),
        Instant::from_seconds(1),
        Minter::Operator,
    );
    let restoring = restoring("reviving-claimed", Some(Vec::new()), Some(vec![waiting]));
    let standing = restoring.standing().await;

    assert!(restoring.staged(&standing).is_ok());

    let kept = Kept::at(&restoring.copy.join(FILE)).unwrap_or_default();
    assert_eq!(kept.keys.first().and_then(|one| one.revoked), Some(NOW));
    assert_eq!(kept.awaiting(claim.as_str()), None);
}

#[tokio::test]
async fn the_cores_own_keys_come_back_from_neither_the_backup_nor_today() {
    let restoring = restoring("reviving-core", Some(Vec::new()), Some(Vec::new()));
    assert_eq!(of_the_core(&restoring.copy), Some(2));
    assert!(std::fs::write(restoring.copy.join(METRICS_RENDERER), "{").is_ok());
    let lock = restoring.copy.join(format!("{FILE}.lock"));
    assert!(std::fs::write(&lock, "").is_ok());
    let standing = restoring.standing().await;

    assert!(restoring.staged(&standing).is_ok());
    assert_eq!(of_the_core(&restoring.copy), Some(0));
    assert!(!lock.exists(), "a file a hold is taken on was put back");

    let landed = standing.landed();
    assert!(landed.is_ok_and(|landed| landed.reseeding && landed.again.is_empty()));
    assert_eq!(of_the_core(&restoring.config), Some(0));
    assert!(restoring.config.join(format!("{FILE}.lock")).exists());
}

#[tokio::test]
async fn a_core_key_the_backup_lacks_is_dropped_too() {
    let restoring = restoring("reviving-lacking", None, None);
    for file in [NOTIFY_EVENTS, METRICS_RENDERER] {
        assert!(std::fs::remove_file(restoring.copy.join(file)).is_ok());
    }
    let standing = restoring.standing().await;

    assert!(restoring.staged(&standing).is_ok());

    assert_eq!(of_the_core(&restoring.copy), Some(0));
}

#[tokio::test]
async fn a_machine_that_kept_no_record_of_keys_names_each_that_works_again() {
    let (gone, stays) = (secret(1), secret(2));
    let restoring = restoring("reviving-unknown", None, None);
    let standing = restoring.standing().await;
    let kept = Kept {
        keys: vec![key("ha", &stays, None), key("old", &gone, Some(THEN))],
    };
    assert!(kept.keep(&restoring.config.join(FILE)).is_ok());

    let landed = standing.landed().unwrap_or_default();

    assert!(
        matches!(landed.again.as_slice(), [one] if one.name == "ha"
            && one.revoke == "lemonfiber key revoke ha"),
        "{:?}",
        landed.again
    );
}

#[tokio::test]
async fn a_record_of_keys_that_cannot_be_read_refuses_the_restore_before_it_starts() {
    let restoring = restoring("reviving-unread", None, Some(Vec::new()));
    assert!(std::fs::write(restoring.config.join(FILE), "{").is_ok());

    let refused = Standing::taken(&restoring.config, NOW).await.err();

    assert_eq!(
        refused.map(|problem| problem.code),
        Some(crate::error::codes::key::UNREADABLE)
    );
}

#[tokio::test]
async fn a_backup_whose_keys_cannot_be_read_is_a_fault_before_anything_is_replaced() {
    let restoring = restoring("reviving-damaged", Some(Vec::new()), None);
    assert!(std::fs::write(restoring.copy.join(FILE), "{").is_ok());
    let standing = restoring.standing().await;

    assert!(restoring
        .staged(&standing)
        .is_err_and(|fault| !fault.committed));
}

#[tokio::test]
async fn no_key_is_made_or_revoked_while_a_restore_holds_them() {
    let restoring = restoring("reviving-held", Some(Vec::new()), None);
    let lock = restoring.config.join(format!("{FILE}.lock"));
    let standing = restoring.standing().await;
    assert!(crate::config::held::taken_elsewhere(&lock));

    drop(standing);

    assert!(!crate::config::held::taken_elsewhere(&lock));
}

#[tokio::test]
async fn a_machine_with_no_configuration_yet_has_no_key_to_hold() {
    let dir = Scratch::new("reviving-bare");
    let config = dir.join("config");

    let standing = Standing::taken(&config, NOW).await;

    assert!(standing.is_ok_and(|standing| standing
        .landed()
        .is_ok_and(|landed| !landed.reseeding && landed.again.is_empty())));
    assert!(!config.exists());
}
