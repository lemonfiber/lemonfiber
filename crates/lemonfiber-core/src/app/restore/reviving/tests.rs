use std::path::{Path, PathBuf};

use lemonfiber_fixtures::ports::Chance;
use lemonfiber_fixtures::scratch::Scratch;

use super::{amended, Landed, Standing};
use crate::app::restore::refused::Refused;
use crate::app::restore::settled::{Became, CoreKeySettled, Settled};
use crate::app::Ctx;
use crate::config::paths::{METRICS_RENDERER, NOTIFY_EVENTS};
use crate::credential::{CoreKey, Opens, Renewed};
use crate::error::Problem;
use crate::instant::Instant;
use crate::journal::Kind;
use crate::keys::{Claim, Kept, Minter, Purpose, Record, Scope, Secret, FILE};
use crate::notify::events::Keyed;
use crate::ports::digest::sha256;
use crate::test_support::a_context;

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
    let mut record = Record::minted(
        name,
        Scope::Read,
        Purpose::Other,
        secret,
        Instant::from_seconds(1),
        Minter::Operator,
    );
    record.revoked = revoked;
    record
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

    /// Where the journal is once the restore landed.
    fn journal(&self) -> PathBuf {
        self.config.join("journal.json")
    }

    /// What this restore came to, what is staged put in place of what stood.
    async fn landed(&self, standing: &Standing) -> Result<Landed, Box<Problem>> {
        standing.landed(&self.ctx(), &self.journal()).await
    }

    fn ctx(&self) -> Ctx {
        let mut ctx = a_context().build();
        ctx.settings.env_file = Some(self.config.join(".env"));
        ctx
    }

    /// Put each file of the staged copy in place, as a restore that lands does.
    fn committed(&self) {
        for entry in std::fs::read_dir(&self.copy)
            .into_iter()
            .flatten()
            .flatten()
        {
            assert!(std::fs::rename(entry.path(), self.config.join(entry.file_name())).is_ok());
        }
    }

    /// Every key the journal says was revoked.
    fn journaled(&self) -> Vec<String> {
        crate::app::recover::journal_at(&self.journal())
            .map(|journal| {
                journal
                    .changes()
                    .iter()
                    .filter_map(|change| match &change.kind {
                        Kind::KeyRevoked { name, .. } => Some(name.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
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

/// A claim, and the key `name` waiting to be collected with it.
fn waiting(name: &str) -> (Claim, Record) {
    let Some(claim) = Claim::mint(&Chance::turning(4)) else {
        unreachable!("no randomness")
    };
    let record = Record::claimed(
        name,
        Scope::Read,
        Purpose::Other,
        &claim,
        Instant::from_seconds(1500),
        Instant::from_seconds(1),
        Minter::Operator,
    );
    (claim, record)
}

#[tokio::test]
async fn a_claim_the_backup_holds_uncollected_comes_back_revoked() {
    let (claim, waiting) = waiting("ha");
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
    let lock = restoring.copy.join(format!("{FILE}.lock"));
    assert!(std::fs::write(&lock, "").is_ok());
    let runs = restoring.copy.join(crate::config::paths::RUN_LOCKS);
    assert!(std::fs::create_dir(&runs).is_ok());
    assert!(std::fs::write(runs.join("recyclarr.lock"), "").is_ok());
    let standing = restoring.standing().await;

    assert!(restoring.staged(&standing).is_ok());
    assert_eq!(of_the_core(&restoring.copy), Some(0));
    assert_eq!(
        of_the_core(&restoring.config),
        Some(2),
        "a restore that is turned back would have dropped them"
    );
    assert!(!lock.exists(), "a file a hold is taken on was put back");
    assert!(!runs.exists(), "a lock of a run was put back");

    restoring.committed();
    let landed = restoring.landed(&standing).await;
    assert!(landed.is_ok_and(|landed| landed.settled.keys.len() == 2 && landed.again.is_empty()));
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

    let landed = restoring.landed(&standing).await.unwrap_or_default();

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

    assert!(restoring.staged(&standing).is_err());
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

    let Ok(standing) = Standing::taken(&config, NOW).await else {
        unreachable!("a machine with no configuration was refused")
    };
    let ctx = a_context().build();
    let landed = standing.landed(&ctx, &dir.join("journal")).await;

    assert!(
        landed.is_ok_and(|landed| landed.settled == Settled::default() && landed.again.is_empty())
    );
    assert!(!config.exists());
}

#[tokio::test]
async fn what_a_restore_revokes_is_in_the_journal_it_put_back_and_a_claim_is_told_of() {
    let gone = secret(1);
    let restoring = restoring(
        "reviving-journaled",
        Some(vec![key("mcp", &gone, Some(THEN))]),
        Some(vec![key("mcp", &gone, None), waiting("ha").1]),
    );
    assert!(std::fs::write(restoring.journal(), "today's, which the backup replaces").is_ok());
    assert!(std::fs::write(restoring.copy.join("journal.json"), "").is_ok());
    let standing = restoring.standing().await;
    assert!(restoring.staged(&standing).is_ok());
    restoring.committed();

    let landed = restoring.landed(&standing).await;

    assert!(
        landed.as_ref().is_ok_and(|landed| landed.claims == ["ha"]),
        "{landed:?}"
    );
    assert_eq!(restoring.journaled(), ["mcp", "ha"]);
    let told: Vec<String> = crate::app::outbox::load(&restoring.ctx())
        .history()
        .into_iter()
        .map(|alert| alert.summary.clone())
        .collect();
    assert!(
        matches!(told.as_slice(), [one] if one.contains("named ha was revoked")),
        "{told:?}"
    );
}

#[tokio::test]
async fn nothing_is_said_to_be_dropped_where_no_service_had_a_key() {
    let restoring = restoring("reviving-unkeyed", Some(Vec::new()), Some(Vec::new()));
    for dir in [&restoring.config, &restoring.copy] {
        assert!(crate::notify::events::emptied(&dir.join(NOTIFY_EVENTS)).is_ok());
        assert!(crate::automations::renderer_emptied(&dir.join(METRICS_RENDERER)).is_ok());
    }
    let standing = restoring.standing().await;
    assert!(restoring.staged(&standing).is_ok());

    let landed = restoring.landed(&standing).await;

    assert!(landed.is_ok_and(|landed| landed.settled == Settled::default()));
}

#[tokio::test]
async fn keys_that_do_not_read_once_put_back_are_an_error_and_never_none() {
    let restoring = restoring("reviving-landed-unread", None, None);
    let standing = restoring.standing().await;
    assert!(std::fs::write(restoring.config.join(FILE), "{").is_ok());

    let landed = restoring.landed(&standing).await;

    assert!(landed.is_err());
}

#[tokio::test]
async fn a_claim_revoked_that_cannot_be_journaled_is_said_and_never_passed_over() {
    let restoring = restoring("reviving-unjournaled", None, Some(vec![waiting("ha").1]));
    let standing = restoring.standing().await;
    assert!(restoring.staged(&standing).is_ok());
    restoring.committed();
    assert!(std::fs::create_dir_all(restoring.journal()).is_ok());

    let landed = restoring.landed(&standing).await;

    assert!(
        landed
            .as_ref()
            .is_ok_and(|landed| landed.unjournaled.is_some() && landed.claims == ["ha"]),
        "{landed:?}"
    );
    let refused = Refused::settled(landed).err();
    assert!(refused.is_some_and(|refused| refused.overwrote
        && refused
            .problem
            .detail
            .is_some_and(|said| said.contains("the journal does not name"))));
}

#[test]
fn a_restore_that_failed_part_way_says_what_became_of_the_keys() {
    let problem = || {
        Box::new(crate::app::restore::refusals::unstaged(
            &crate::archive::Fault::new("disk full"),
        ))
    };
    let detail = |landed: Result<Landed, Box<Problem>>| {
        amended(problem(), &landed).detail.unwrap_or_default()
    };

    let dropped = detail(Ok(Landed {
        claims: vec!["ha".to_owned()],
        settled: Settled {
            keys: vec![CoreKeySettled {
                key: CoreKey {
                    plugin: Some("sonarr".to_owned()),
                    service: "sonarr-adapter".to_owned(),
                    opens: Opens::Events,
                    renewed: Renewed::Seed,
                    revoke: String::new(),
                },
                became: Became::Dropped,
                why: None,
            }],
            unread: Some("damaged".to_owned()),
        },
        ..Landed::default()
    }));
    assert!(
        dropped.starts_with("disk full; ")
            && dropped
                .contains("sonarr-adapter was dropped, so it cannot tell lemonfiber what happened")
            && dropped.contains("lemonfiber seed gives it one")
            && dropped.contains("cannot all be told: damaged")
            && dropped.contains("mint new ones: ha"),
        "{dropped}"
    );
    let unsettled = detail(Err(problem()));
    assert!(unsettled.contains("may work again"), "{unsettled}");
    assert_eq!(detail(Ok(Landed::default())), "disk full");
}

#[tokio::test]
async fn a_key_dropped_is_told_by_what_was_put_back_and_not_by_what_stood() {
    let restoring = restoring("reviving-told", None, None);
    let mut register = crate::plugin::Register::empty();
    let mut adapter = crate::test_support::a_placed("sonarr-adapter", &[], Some(8080));
    adapter.speaks = vec!["library.curate@1".to_owned()];
    let plugin = crate::test_support::an_installed("sonarr", vec![adapter]);
    assert!(register.record(plugin).is_ok());
    let text = register.to_json().unwrap_or_default();
    assert!(std::fs::write(restoring.copy.join(crate::config::paths::PLUGINS), text).is_ok());
    let standing = restoring.standing().await;
    assert!(restoring.staged(&standing).is_ok());
    restoring.committed();

    let landed = restoring.landed(&standing).await.unwrap_or_default();

    let told: Vec<(&str, Option<&str>, Renewed)> = landed
        .settled
        .keys
        .iter()
        .map(|one| {
            (
                one.key.service.as_str(),
                one.key.plugin.as_deref(),
                one.key.renewed,
            )
        })
        .collect();
    assert_eq!(
        told,
        [
            ("grafana-adapter", None, Renewed::Nothing),
            ("sonarr-adapter", Some("sonarr"), Renewed::Seed)
        ]
    );
}

#[tokio::test]
async fn a_file_of_the_cores_keys_that_does_not_read_is_said_with_why() {
    let restoring = restoring("reviving-core-unread", None, None);
    assert!(std::fs::write(restoring.copy.join(METRICS_RENDERER), "{").is_ok());
    let standing = restoring.standing().await;
    assert!(restoring.staged(&standing).is_ok());

    let landed = restoring.landed(&standing).await.unwrap_or_default();

    assert_eq!(of_the_core(&restoring.copy), Some(0));
    assert!(
        landed
            .settled
            .unread
            .as_ref()
            .is_some_and(|why| why.contains(METRICS_RENDERER)),
        "{:?}",
        landed.settled
    );
}

/// A copy without lemonfiber's configuration has no key to correct, and one with something a hold
/// would be taken on that cannot go is a fault.
#[tokio::test]
async fn a_copy_is_corrected_only_where_it_holds_the_configuration() {
    let restoring = restoring("reviving-elsewhere", None, None);
    let standing = restoring.standing().await;
    let elsewhere = restoring.config.join("elsewhere");

    assert!(standing
        .staged(&[(elsewhere.clone(), elsewhere.clone())])
        .is_ok());
    assert!(standing
        .staged(&[(restoring.config.clone(), elsewhere)])
        .is_ok());
    assert_eq!(of_the_core(&restoring.copy), Some(2));

    let held = restoring.copy.join("keys.json.lock/in-the-way");
    assert!(std::fs::create_dir_all(held).is_ok());
    assert!(restoring.staged(&standing).is_err());
}

/// Keys that could not be read once everything was in place leave a restore that overwrote.
#[test]
fn a_restore_whose_keys_do_not_read_afterwards_is_said_to_have_overwritten() {
    let unread = crate::app::restore::refusals::corrupt(&crate::archive::Fault::new("cut short"));

    let refused = Refused::settled(Err(Box::new(unread))).err();

    assert!(refused.is_some_and(|refused| refused.overwrote));
}
