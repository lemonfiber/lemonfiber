use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;

use super::fixtures::{bare, installed, ready, unregistered};
use super::{HOLDS_NONE, NO_CURATOR, THE_PRESET, listed, sync, syncing};
use crate::app::{AnnounceAction, CrossSeedAction};
use crate::model::{AutomationKind, Proof, ProofState, QualitySync, SyncDiff, SyncState};

/// A curator `curator` whose read-back came to `state`, last run at `checked`.
fn curator(curator: &str, state: ProofState, checked: Option<u64>) -> QualitySync {
    QualitySync {
        curator: curator.to_owned(),
        media_type: "tv".to_owned(),
        state: SyncState::InSync,
        diff: SyncDiff::default(),
        differences: Vec::new(),
        proof: Proof {
            state,
            checked,
            against: format!("{curator}'s scores"),
            why: (state != ProofState::Working).then(|| format!("{curator} was not read back")),
        },
        applied: None,
    }
}

#[test]
fn a_sync_holding_no_curator_is_unproven_saying_so() {
    assert_eq!(
        syncing(&[]),
        Proof {
            state: ProofState::Unproven,
            checked: None,
            against: NO_CURATOR.to_owned(),
            why: Some(HOLDS_NONE.to_owned()),
        }
    );
}

#[test]
fn a_sync_works_where_every_curator_was_read_back_and_was_checked_when_the_oldest_was() {
    assert_eq!(
        syncing(&[
            curator("sonarr", ProofState::Working, Some(200)),
            curator("radarr", ProofState::Working, Some(100)),
        ]),
        Proof {
            state: ProofState::Working,
            checked: Some(100),
            against: "sonarr's scores, radarr's scores".to_owned(),
            why: None,
        }
    );
}

#[test]
fn one_curator_not_read_back_leaves_the_sync_unproven_before_unknown_naming_it() {
    let proof = syncing(&[
        curator("sonarr", ProofState::Unknown, Some(200)),
        curator("radarr", ProofState::Unproven, None),
    ]);
    assert_eq!(proof.state, ProofState::Unproven);
    assert_eq!(proof.checked, None);
    assert_eq!(
        proof.why.as_deref(),
        Some("radarr: radarr was not read back")
    );

    let unknown = syncing(&[
        curator("sonarr", ProofState::Working, Some(200)),
        curator("radarr", ProofState::Unknown, Some(300)),
    ]);
    assert_eq!(unknown.state, ProofState::Unknown);
    assert_eq!(unknown.checked, Some(200));
    assert_eq!(
        unknown.why.as_deref(),
        Some("radarr: radarr was not read back")
    );
}

/// What the catalogue gives every curator's preset, the sync having last run at 100.
const CATALOGUE: &str = r#"{"catalogue":"read","intended":{"formats":["WEB Tier 01"],"profiles":[{"name":"WEB-1080p","minimum":0,"cutoff":10000,"scores":[{"format":"WEB Tier 01","score":1700}]}],"ran":100}}"#;

/// A curator holding what the catalogue gives.
const HELD: &str = r#"{"formats":[{"id":1,"name":"WEB Tier 01"}],"profiles":[{"id":4,"name":"WEB-1080p","minimum":0,"cutoff":10000,"scores":[{"format":"WEB Tier 01","score":1700}]}]}"#;

/// A machine syncing its curators over a stack that declares no exporter.
fn unmetered(name: &str, http: std::sync::Arc<Fake>) -> crate::app::Ctx {
    let mut ctx = crate::test_support::syncing::running(name, http);
    ctx.stack = crate::test_support::unmetered();
    ctx
}

#[tokio::test]
async fn a_stack_whose_quality_sync_is_read_back_lists_it_working_by_its_service() {
    let http = Fake::by_path(vec![
        ("/intended", Answer::reply(200, CATALOGUE)),
        ("/custom_formats", Answer::reply(200, HELD)),
    ]);
    let ctx = unmetered("automations-working", http);

    let listed = listed(&ctx).await.unwrap_or_default();

    assert_eq!(listed.automations.len(), 1, "{listed:?}");
    let Some(sync) = listed.automations.first() else {
        return;
    };
    assert_eq!(sync.kind, AutomationKind::QualitySync);
    assert_eq!(sync.name, "sync");
    assert_eq!(sync.proof.state, ProofState::Working, "{sync:?}");
}

#[tokio::test]
async fn a_preset_that_cannot_be_read_leaves_the_sync_unknown_saying_why() {
    let http = Fake::by_path(vec![]);
    let ctx = crate::test_support::syncing::running("automations-unread-preset", http);
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::QUALITY);
    let _ = std::fs::write(at.unwrap_or_default(), "not a selection");

    let listed = listed(&ctx).await.unwrap_or_default();

    let Some(sync) = listed.automations.first() else {
        unreachable!("the sync is listed: {listed:?}");
    };
    assert_eq!(sync.proof.state, ProofState::Unknown);
    assert_eq!(sync.proof.against, THE_PRESET);
    assert!(sync.proof.why.is_some());
}

/// A context over the carried stack, its `recyclarr` kept running as a service of the
/// stack's own that provides the quality sync.
fn syncing_in_the_stack(name: &str) -> crate::app::Ctx {
    use crate::test_support::Holds as _;
    let mut stack = lemonfiber_fixtures::stack::carried();
    stack
        .get_mut("service")
        .and_then(toml::Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_table_mut)
        .filter(|service| service.get("id").and_then(toml::Value::as_str) == Some("recyclarr"))
        .for_each(|service| {
            service.remove("schedule");
            service.remove("args");
            service.insert(
                "provides".to_owned(),
                toml::Value::Array(vec![toml::Value::String(sync::CAPABILITY.to_owned())]),
            );
        });
    let fork = lemonfiber_fixtures::scratch::Scratch::unmade(&format!("{name}-fork"));
    lemonfiber_fixtures::stack::manifest_written(
        &fork,
        &toml::to_string(&stack).unwrap_or_default(),
    );
    let mut ctx = crate::test_support::syncing::running(name, Fake::by_path(vec![]));
    ctx.stack = crate::stack::Source::External(fork.leaked());
    ctx.holding(fork)
}

#[tokio::test]
async fn the_stacks_own_quality_sync_holding_no_curator_is_listed_unproven() {
    let ctx = syncing_in_the_stack("automations-own");
    let register = crate::plugin::Register::empty()
        .to_json()
        .unwrap_or_default();
    let directory = ctx.settings.stack_dir.clone().unwrap_or_default();
    let _ = std::fs::write(directory.join(crate::config::paths::PLUGINS), register);

    let listed = listed(&ctx).await.unwrap_or_default();

    let Some(sync) = listed.automations.first() else {
        unreachable!("the stack's own sync is listed: {listed:?}");
    };
    assert_eq!(sync.name, "recyclarr");
    assert_eq!(sync.proof, syncing(&[]));
}

#[tokio::test]
async fn a_kept_part_the_shipped_stack_runs_at_its_times_fills_no_quality_sync() {
    let ctx = unmetered("automations-kept", Fake::by_path(vec![]));
    let register = crate::plugin::Register::empty()
        .to_json()
        .unwrap_or_default();
    let directory = ctx.settings.stack_dir.clone().unwrap_or_default();
    let _ = std::fs::write(directory.join(crate::config::paths::PLUGINS), register);

    assert_eq!(
        listed(&ctx).await.map(|listed| listed.automations),
        Ok(Vec::new())
    );
}

#[tokio::test]
async fn a_stack_running_no_quality_sync_lists_none_and_one_that_cannot_be_read_is_refused() {
    let http = Fake::by_path(vec![]);
    let mut ctx = unmetered("automations-none", http);
    ctx.settings.unmanaged = vec![
        ("sync".to_owned(), "mine".to_owned()),
        ("recyclarr".to_owned(), "mine".to_owned()),
    ];

    assert_eq!(
        listed(&ctx).await.map(|listed| listed.automations),
        Ok(Vec::new())
    );

    let directory = ctx.settings.stack_dir.clone().unwrap_or_default();
    let _ = std::fs::write(directory.join(crate::config::paths::PLUGINS), "not json");
    assert!(listed(&ctx).await.is_err());
}

#[tokio::test]
async fn a_cross_seed_tool_or_an_announce_watcher_installed_is_listed_unproven_by_its_service() {
    for (service, capability, kind) in [
        ("cross-seed", "torrent.crossseed", AutomationKind::CrossSeed),
        ("autobrr", "release.announce", AutomationKind::Announce),
    ] {
        let project = Scratch::new(&format!("automations-{service}"));
        let ctx = installed(
            &project,
            service,
            capability,
            &[],
            Fake::by_path(vec![ready()]),
        );

        let listed = listed(&ctx)
            .await
            .unwrap_or_else(|problem| unreachable!("{problem:?}"));

        assert!(
            listed.automations.iter().any(|one| one.kind == kind
                && one.name == service
                && one.proof.state == ProofState::Unproven),
            "{:?}",
            listed.automations
        );
    }
}

#[tokio::test]
async fn a_stack_whose_plugins_cannot_be_read_refuses_every_automation_it_runs() {
    let project = Scratch::new("automations-unregistered");
    let ctx = installed(
        &project,
        "cross-seed",
        "torrent.crossseed",
        &[],
        Fake::by_path(Vec::new()),
    );
    unregistered(&ctx);

    assert!(
        super::crossseeding::answered(&ctx, CrossSeedAction::Show)
            .await
            .is_err()
    );
    assert!(
        super::announcing::answered(&ctx, AnnounceAction::Show)
            .await
            .is_err()
    );
}

#[test]
fn a_rehearsal_changes_nothing_kept_beside_the_configuration() {
    let project = Scratch::new("automations-rehearsed-kept");
    let mut ctx = bare(&project, "cross-seed", &[], Fake::by_path(Vec::new()));
    ctx.dry_run = true;

    super::kept::amend_beside(
        &ctx,
        crate::config::paths::CROSS_SEED,
        |kept: &mut Vec<String>| kept.push("rehearsed".to_owned()),
    );

    let kept: Vec<String> = super::kept::beside(&ctx, crate::config::paths::CROSS_SEED);
    assert!(kept.is_empty(), "{kept:?}");
}
