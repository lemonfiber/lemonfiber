use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{explained, reconciled};
use crate::app::Ctx;
use crate::model::{QualitySync, ScoreStanding, SyncApplied, SyncState};
use crate::ports::media::Kind as MediaKind;
use crate::quality::{Preset, Selection};
use crate::test_support::syncing::{curator, CATALOGUE};

/// What a sync answers for a configuration nobody edited by hand.
const NOTHING_EDITED: &str = "null";

/// What the sync answers it last applied for every curator: the preset each is held to.
fn applied() -> String {
    format!("\"{}\"", Preset::default_preset().label())
}

/// A sync and curators answering every operation a sync asks, the curator's profile
/// scoring the catalogue's format `score`, each answer given in place of the default
/// where `instead` names its operation.
fn answering(score: i32, instead: Vec<(&'static str, Answer)>) -> Arc<Fake> {
    let mut routes: Vec<(&'static str, Answer)> = vec![
        ("/intended", Answer::reply(200, CATALOGUE)),
        ("/custom_formats", Answer::reply(200, curator(score))),
        ("/edited", Answer::reply(200, NOTHING_EDITED)),
        ("/applied", Answer::reply(200, applied())),
        ("/apply", Answer::reply(204, "")),
        ("/remove_custom_format", Answer::reply(204, "")),
    ];
    for (operation, answer) in instead {
        routes.retain(|(named, _)| *named != operation);
        routes.push((operation, answer));
    }
    Fake::by_path(routes)
}

/// A machine holding a sync speaking `quality.sync` and each curator's adapter keyed and
/// running, answering as `http` does, rehearsing where `dry_run`.
fn machine(name: &str, http: Arc<Fake>, dry_run: bool) -> Ctx {
    let mut ctx = crate::test_support::syncing::machine(name, http, dry_run);
    crate::test_support::syncing::curating(&mut ctx);
    ctx
}

/// Every curator `ctx` holds, reconciled.
async fn reconcile(ctx: &Ctx) -> Vec<QualitySync> {
    let Some((_, _, fillers)) = crate::seed::run::managed(ctx) else {
        return Vec::new();
    };
    reconciled(
        ctx,
        &fillers,
        &Selection::everywhere(Preset::default_preset()),
    )
    .await
}

/// What each curator's sync did.
fn outcomes(synced: &[QualitySync]) -> Vec<Option<SyncApplied>> {
    synced.iter().map(|one| one.applied.clone()).collect()
}

/// How many times `http` was asked at a path ending in `operation`.
fn asked(http: &Fake, operation: &str) -> usize {
    http.requests()
        .iter()
        .filter(|request| request.url.ends_with(operation))
        .count()
}

/// Every quality sync journalled under `ctx`.
fn journalled(ctx: &Ctx) -> Vec<crate::journal::Kind> {
    crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .map(|journal| {
            journal
                .changes()
                .iter()
                .filter(|change| change.operation == crate::quality::OPERATION)
                .map(|change| change.kind.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// Pruning switched on for `ctx`.
fn pruning(ctx: &Ctx) {
    let settings = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name(crate::config::paths::SETTINGS))
        .unwrap_or_default();
    assert!(crate::settings::store::recorded(
        &settings,
        &[(crate::settings::own::QUALITY_PRUNE, Some("on"))].into()
    )
    .is_ok());
}

#[tokio::test]
async fn a_rehearsal_answers_each_diff_writes_nothing_and_is_previewed() {
    let http = answering(50, Vec::new());
    let ctx = machine("reconciling-rehearsal", Arc::clone(&http), true);

    let synced = reconcile(&ctx).await;

    assert!(!synced.is_empty());
    assert!(
        synced.iter().all(|one| one.state == SyncState::Previewed
            && one.applied == Some(SyncApplied::Rehearsed)
            && one.diff.scores_changed.len() == 1),
        "{synced:?}"
    );
    assert_eq!(asked(&http, "/apply"), 0);
    assert!(journalled(&ctx).is_empty());
}

#[tokio::test]
async fn an_apply_journals_each_diff_before_writing_and_then_waits_for_the_sync() {
    let http = answering(50, Vec::new());
    let ctx = machine("reconciling-apply", Arc::clone(&http), false);

    let synced = reconcile(&ctx).await;

    assert!(!synced.is_empty());
    assert!(
        synced.iter().all(|one| one.state == SyncState::Waiting
            && one.applied == Some(SyncApplied::Written)),
        "{synced:?}"
    );
    assert_eq!(asked(&http, "/apply"), synced.len());
    assert_eq!(asked(&http, "/remove_custom_format"), 0);
    let journal = journalled(&ctx);
    assert_eq!(journal.len(), synced.len());
    assert!(journal.iter().all(|kind| matches!(
        kind,
        crate::journal::Kind::QualitySynced { diff, .. } if diff.scores_changed.len() == 1
    )));
}

#[tokio::test]
async fn pruning_removes_each_format_the_preset_does_not_name_by_its_id() {
    let http = answering(1_700, Vec::new());
    let ctx = machine("reconciling-pruning", Arc::clone(&http), false);
    pruning(&ctx);

    let synced = reconcile(&ctx).await;

    assert!(!synced.is_empty());
    assert!(synced
        .iter()
        .all(|one| one.diff.formats_removed == vec!["Mine".to_owned()]
            && one.applied == Some(SyncApplied::Written)));
    let removals: Vec<String> = http
        .requests()
        .iter()
        .filter(|request| request.url.ends_with("/remove_custom_format"))
        .map(|request| request.body.clone().unwrap_or_default())
        .collect();
    assert_eq!(removals.len(), synced.len());
    assert!(
        removals.iter().all(|body| body.contains('2')),
        "{removals:?}"
    );
}

#[tokio::test]
async fn a_curator_already_holding_the_preset_is_left_unwritten() {
    let http = answering(1_700, Vec::new());
    let ctx = machine("reconciling-unchanged", Arc::clone(&http), false);

    let synced = reconcile(&ctx).await;

    assert!(!synced.is_empty());
    assert!(synced
        .iter()
        .all(|one| one.state == SyncState::InSync && one.applied == Some(SyncApplied::Unchanged)));
    assert_eq!(asked(&http, "/apply"), 0);
    assert!(journalled(&ctx).is_empty());
}

#[tokio::test]
async fn a_hand_edit_to_the_syncs_configuration_is_kept_rather_than_written_over() {
    let edit = r#"{"path":"recyclarr.yml","on_disk":"min: 0\n","preset":"min: 25\n"}"#;
    let http = answering(50, vec![("/edited", Answer::reply(200, edit))]);
    let ctx = machine("reconciling-kept", Arc::clone(&http), false);

    let synced = reconcile(&ctx).await;

    assert!(!synced.is_empty());
    assert!(
        synced
            .iter()
            .all(|one| matches!(&one.applied, Some(SyncApplied::Kept { path }) if path.contains("recyclarr.yml"))),
        "{synced:?}"
    );
    assert_eq!(asked(&http, "/apply"), 0);
}

#[tokio::test]
async fn a_hand_edit_answered_under_a_name_that_is_not_a_path_is_refused() {
    let edit = r#"{"path":"","on_disk":"min: 0\n","preset":"min: 25\n"}"#;
    let http = answering(50, vec![("/edited", Answer::reply(200, edit))]);
    let ctx = machine("reconciling-unnamed", Arc::clone(&http), false);

    let synced = reconcile(&ctx).await;

    assert!(!synced.is_empty());
    assert!(
        synced.iter().all(|one| matches!(
            &one.applied,
            Some(SyncApplied::Refused { why }) if why.contains("not a path")
        )),
        "{synced:?}"
    );
    assert_eq!(asked(&http, "/apply"), 0);
}

#[tokio::test]
async fn a_sync_or_curator_that_does_not_answer_is_left_unwritten_saying_why() {
    for (name, instead, pruned) in [
        (
            "reconciling-edited-down",
            ("/edited", Answer::reply(500, "down")),
            false,
        ),
        (
            "reconciling-applied-down",
            ("/applied", Answer::reply(500, "down")),
            false,
        ),
        (
            "reconciling-apply-down",
            ("/apply", Answer::reply(500, "down")),
            false,
        ),
        (
            "reconciling-remove-down",
            ("/remove_custom_format", Answer::reply(500, "down")),
            true,
        ),
    ] {
        let http = answering(50, vec![instead]);
        let ctx = machine(name, http, false);
        if pruned {
            pruning(&ctx);
        }

        let synced = reconcile(&ctx).await;

        assert!(!synced.is_empty(), "{name}");
        assert!(
            outcomes(&synced)
                .iter()
                .all(|one| matches!(one, Some(SyncApplied::Refused { .. }))),
            "{name}: {synced:?}"
        );
    }
}

#[tokio::test]
async fn a_sync_taking_the_preset_up_only_once_it_restarts_is_restarted_once_or_said_not_to_be() {
    let restarting = || {
        answering(
            50,
            vec![
                ("/apply", Answer::reply(200, r#""on-restart""#)),
                ("/lemonfiber/adapter/v1/ready", Answer::reply(200, "true")),
            ],
        )
    };
    let http = restarting();
    let ctx = machine("reconciling-restart", Arc::clone(&http), false);

    let synced = reconcile(&ctx).await;

    assert!(!synced.is_empty());
    assert!(
        synced
            .iter()
            .all(|one| one.applied == Some(SyncApplied::Written)),
        "{synced:?}"
    );

    let mut stuck = machine("reconciling-unrestarted", restarting(), false);
    stuck.seams.runner = Arc::new(lemonfiber_fixtures::support::Scripted(Err(
        crate::ports::process::Failure::NotFound {
            program: "docker".to_owned(),
        },
    )));
    let keyless = crate::test_support::curators::FILM.installed();
    if let Some(installed) = &keyless {
        crate::settings::forgotten(&stuck, installed);
    }

    let unrestarted = reconcile(&stuck).await;

    assert!(keyless.is_some());
    let (unwritten, refused): (Vec<_>, Vec<_>) =
        unrestarted.iter().partition(|one| one.applied.is_none());
    assert_eq!(unwritten.len(), 1, "{unrestarted:?}");
    assert!(!refused.is_empty(), "{unrestarted:?}");
    assert!(
        refused.iter().all(|one| matches!(
            &one.applied,
            Some(SyncApplied::Refused { why }) if why.contains("starts again")
        )),
        "{unrestarted:?}"
    );
    assert_eq!(asked(&http, "/apply"), synced.len());
}

#[tokio::test]
async fn an_unreadable_catalogue_writes_nothing() {
    let http = answering(
        50,
        vec![(
            "/intended",
            Answer::reply(200, r#"{"catalogue":"unreadable","why":"no clone"}"#),
        )],
    );
    let ctx = machine("reconciling-unreadable", Arc::clone(&http), false);

    let synced = reconcile(&ctx).await;

    assert!(!synced.is_empty());
    assert!(synced
        .iter()
        .all(|one| one.state == SyncState::SourceUnavailable && one.applied.is_none()));
    assert_eq!(asked(&http, "/apply"), 0);
}

#[tokio::test]
async fn a_journal_that_cannot_be_written_stops_the_write_and_the_first_hand_over() {
    for (name, instead) in [
        ("reconciling-unjournalled", Vec::new()),
        (
            "reconciling-unjournalled-first",
            vec![
                ("/applied", Answer::reply(200, NOTHING_APPLIED)),
                ("/intended", Answer::reply(200, NOT_FETCHED)),
            ],
        ),
    ] {
        let http = answering(50, instead);
        let ctx = machine(name, Arc::clone(&http), false);
        let Some(journal) = crate::app::targets::layout(&ctx).map(|paths| paths.journal()) else {
            unreachable!("the machine has a layout");
        };
        let _ = std::fs::remove_file(&journal);
        let _ = std::fs::create_dir_all(&journal);

        let synced = reconcile(&ctx).await;

        assert!(!synced.is_empty(), "{name}");
        assert!(
            synced.iter().all(|one| matches!(
                &one.applied,
                Some(SyncApplied::Refused { why }) if why.contains("could not be journalled")
            )),
            "{name}: {synced:?}"
        );
        assert_eq!(asked(&http, "/apply"), 0, "{name}");
    }
}

#[tokio::test]
async fn a_stack_with_nowhere_to_journal_writes_nothing() {
    let http = answering(50, Vec::new());
    let mut ctx = machine("reconciling-nowhere", Arc::clone(&http), false);
    let Some((_, _, fillers)) = crate::seed::run::managed(&ctx) else {
        unreachable!("the machine is managed");
    };
    ctx.settings.stack_dir = None;

    let synced = reconciled(
        &ctx,
        &fillers,
        &Selection::everywhere(Preset::default_preset()),
    )
    .await;

    assert!(!synced.is_empty());
    assert!(
        synced.iter().all(|one| matches!(
            &one.applied,
            Some(SyncApplied::Refused { why }) if why == super::NOWHERE
        )),
        "{synced:?}"
    );
    assert_eq!(asked(&http, "/apply"), 0);
}

#[tokio::test]
async fn a_secret_store_that_cannot_be_read_asks_and_writes_nothing() {
    let http = answering(50, Vec::new());
    let ctx = machine("reconciling-unmasked", Arc::clone(&http), false);
    let _ = std::fs::write(
        crate::settings::secrets_at(&ctx).unwrap_or_default(),
        "not a store",
    );

    let synced = reconcile(&ctx).await;

    assert!(!synced.is_empty());
    assert!(synced
        .iter()
        .all(|one| one.state == SyncState::Unconfigured && one.applied.is_none()));
    assert!(!http.asked_for("/intended"));
    assert_eq!(asked(&http, "/apply"), 0);
}

#[tokio::test]
async fn a_curator_not_yet_askable_or_holding_no_key_is_unconfigured() {
    let unasked = crate::test_support::syncing::machine(
        "reconciling-unasked",
        answering(50, Vec::new()),
        false,
    );
    let mut unasked_sync = machine("reconciling-sync-unasked", answering(50, Vec::new()), false);
    unasked_sync.seams.engine = Arc::new(crate::test_support::adapted::running(
        &crate::test_support::curators::ALL,
    ));
    let keyless = machine("reconciling-keyless", answering(50, Vec::new()), false);
    for curator in crate::test_support::curators::ALL {
        if let Some(installed) = curator.installed() {
            crate::settings::forgotten(&keyless, &installed);
        }
    }
    for (ctx, why) in [
        (&unasked, "cannot be asked yet"),
        (&unasked_sync, "cannot be asked yet"),
        (&keyless, "holds no key"),
    ] {
        let synced = reconcile(ctx).await;
        assert!(!synced.is_empty());
        assert!(
            synced.iter().all(|one| one.state == SyncState::Unconfigured
                && one.applied.is_none()
                && one
                    .proof
                    .why
                    .as_deref()
                    .is_some_and(|said| said.contains(why))),
            "{synced:?}"
        );
    }
}

/// What the sync answers it last applied, where that is a preset other than the one
/// every curator is held to.
const ANOTHER_APPLIED: &str = r#""maximum""#;

/// Every curator `ctx` holds, held to its preset by the seeding run.
async fn seed(ctx: &Ctx) -> Vec<crate::seed::Wiring> {
    let Some((_, _, fillers)) = crate::seed::run::managed(ctx) else {
        return Vec::new();
    };
    super::super::seed_quality(ctx, &fillers).await
}

#[tokio::test]
async fn a_seed_changing_the_preset_journals_each_diff_before_writing() {
    let http = answering(50, vec![("/applied", Answer::reply(200, ANOTHER_APPLIED))]);
    let ctx = machine("reconciling-seed-change", Arc::clone(&http), false);

    let wirings = seed(&ctx).await;

    assert!(!wirings.is_empty());
    assert!(
        wirings
            .iter()
            .all(|one| one.state == crate::seed::State::Wired),
        "{wirings:?}"
    );
    assert_eq!(asked(&http, "/custom_formats"), wirings.len());
    assert_eq!(asked(&http, "/apply"), wirings.len());
    let journal = journalled(&ctx);
    assert_eq!(journal.len(), wirings.len());
    assert!(journal.iter().all(|kind| matches!(
        kind,
        crate::journal::Kind::QualitySynced { diff, .. } if diff.scores_changed.len() == 1
    )));
}

#[tokio::test]
async fn a_seed_changing_the_preset_writes_nothing_while_the_catalogue_or_curator_is_unread() {
    for (name, instead) in [
        (
            "reconciling-seed-unread-catalogue",
            (
                "/intended",
                Answer::reply(200, r#"{"catalogue":"unreadable","why":"no clone"}"#),
            ),
        ),
        (
            "reconciling-seed-unread-curator",
            ("/custom_formats", Answer::reply(503, "")),
        ),
    ] {
        let http = answering(
            50,
            vec![("/applied", Answer::reply(200, ANOTHER_APPLIED)), instead],
        );
        let ctx = machine(name, Arc::clone(&http), false);

        let wirings = seed(&ctx).await;

        assert!(!wirings.is_empty(), "{name}");
        assert!(
            wirings
                .iter()
                .all(|one| matches!(one.state, crate::seed::State::Skipped { .. })),
            "{name}: {wirings:?}"
        );
        assert_eq!(asked(&http, "/apply"), 0, "{name}");
        assert!(journalled(&ctx).is_empty(), "{name}");
    }
}

#[tokio::test]
async fn a_seed_changing_the_preset_whose_prune_fails_says_so_after_writing() {
    let http = answering(
        1_700,
        vec![
            ("/applied", Answer::reply(200, ANOTHER_APPLIED)),
            ("/remove_custom_format", Answer::reply(500, "")),
        ],
    );
    let ctx = machine("reconciling-seed-prune", Arc::clone(&http), false);
    pruning(&ctx);

    let wirings = seed(&ctx).await;

    assert!(!wirings.is_empty());
    assert!(
        wirings.iter().all(|one| matches!(
            &one.state,
            crate::seed::State::Failed { detail } if detail.contains("removing the custom format Mine")
        )),
        "{wirings:?}"
    );
    assert_eq!(asked(&http, "/apply"), wirings.len());
    assert_eq!(journalled(&ctx).len(), wirings.len());
}

#[tokio::test]
async fn a_seed_changing_the_preset_with_no_store_to_mask_against_writes_nothing() {
    let http = answering(50, vec![("/applied", Answer::reply(200, ANOTHER_APPLIED))]);
    let ctx = machine("reconciling-seed-unmasked", Arc::clone(&http), false);
    let settings = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name(crate::config::paths::SETTINGS))
        .unwrap_or_default();
    let _ = std::fs::write(settings, "not a store");

    let wirings = seed(&ctx).await;

    assert!(!wirings.is_empty());
    assert!(
        wirings
            .iter()
            .all(|one| matches!(
                &one.state,
                crate::seed::State::Failed { detail } if detail.contains("secret store could not be read")
            )),
        "{wirings:?}"
    );
    assert_eq!(asked(&http, "/apply"), 0);
    assert!(journalled(&ctx).is_empty());
}

/// What a sync answers for a curator it has applied nothing to.
const NOTHING_APPLIED: &str = "null";

/// What a sync that has not fetched its catalogue yet answers for it.
const NOT_FETCHED: &str = r#"{"catalogue":"unreadable","why":"no clone"}"#;

/// What a run says of a quality sync that did not answer.
const UNANSWERED: &str = "the quality sync did not answer";

/// Every curator `ctx` holds, proved.
async fn prove(ctx: &Ctx) -> Vec<QualitySync> {
    let Some((_, _, fillers)) = crate::seed::run::managed(ctx) else {
        return Vec::new();
    };
    super::super::proved(
        ctx,
        &fillers,
        &Selection::everywhere(Preset::default_preset()),
    )
    .await
}

/// Whether every entry of `journal` records the default preset handed with no diff, the
/// catalogue unread.
fn handed_with_no_diff(journal: &[crate::journal::Kind]) -> bool {
    journal.iter().all(|kind| {
        matches!(
            kind,
            crate::journal::Kind::QualitySynced { unread: Some(unread), .. }
                if unread.preset == Preset::default_preset().label() && unread.why == "no clone"
        )
    })
}

#[tokio::test]
async fn a_seed_handing_a_sync_its_first_preset_journals_its_diff_where_the_catalogue_reads() {
    let http = answering(50, vec![("/applied", Answer::reply(200, NOTHING_APPLIED))]);
    let ctx = machine("reconciling-seed-first", Arc::clone(&http), false);

    let wirings = seed(&ctx).await;

    assert!(!wirings.is_empty());
    assert!(
        wirings
            .iter()
            .all(|one| one.state == crate::seed::State::Wired),
        "{wirings:?}"
    );
    assert_eq!(asked(&http, "/apply"), wirings.len());
    let journal = journalled(&ctx);
    assert_eq!(journal.len(), wirings.len());
    assert!(journal.iter().all(|kind| matches!(
        kind,
        crate::journal::Kind::QualitySynced { diff, .. } if diff.scores_changed.len() == 1
    )));
}

#[tokio::test]
async fn a_seed_handing_a_first_preset_before_the_catalogue_is_fetched_journals_it_and_waits() {
    let http = answering(
        50,
        vec![
            ("/applied", Answer::reply(200, NOTHING_APPLIED)),
            ("/intended", Answer::reply(200, NOT_FETCHED)),
        ],
    );
    let ctx = machine("reconciling-seed-first-unfetched", Arc::clone(&http), false);

    let wirings = seed(&ctx).await;

    assert!(!wirings.is_empty());
    assert!(
        wirings
            .iter()
            .all(|one| one.state == crate::seed::State::Wired),
        "{wirings:?}"
    );
    assert_eq!(asked(&http, "/custom_formats"), wirings.len());
    assert_eq!(asked(&http, "/apply"), wirings.len());
    let journal = journalled(&ctx);
    assert_eq!(journal.len(), wirings.len());
    assert!(handed_with_no_diff(&journal), "{journal:?}");

    let proved = prove(&ctx).await;

    assert_eq!(proved.len(), wirings.len());
    assert!(
        proved.iter().all(|one| one.state == SyncState::Waiting
            && one.proof.state == crate::model::ProofState::Unproven
            && one
                .proof
                .why
                .as_deref()
                .is_some_and(|why| why.contains("no clone"))),
        "{proved:?}"
    );
}

#[tokio::test]
async fn a_first_preset_is_not_handed_while_the_curator_is_unread_too() {
    let http = answering(
        50,
        vec![
            ("/applied", Answer::reply(200, NOTHING_APPLIED)),
            ("/intended", Answer::reply(200, NOT_FETCHED)),
            ("/custom_formats", Answer::reply(503, "")),
        ],
    );
    let ctx = machine("reconciling-seed-first-unread", Arc::clone(&http), false);

    let wirings = seed(&ctx).await;

    assert!(!wirings.is_empty());
    assert!(
        wirings
            .iter()
            .all(|one| matches!(one.state, crate::seed::State::Skipped { .. })),
        "{wirings:?}"
    );
    assert_eq!(asked(&http, "/apply"), 0);
    assert!(journalled(&ctx).is_empty());
}

#[tokio::test]
async fn a_catalogue_unread_with_no_write_waiting_is_unavailable_and_not_waiting() {
    let http = answering(50, vec![("/intended", Answer::reply(200, NOT_FETCHED))]);
    let ctx = machine("reconciling-prove-unfetched", Arc::clone(&http), false);

    let proved = prove(&ctx).await;

    assert!(!proved.is_empty());
    assert!(
        proved
            .iter()
            .all(|one| one.state == SyncState::SourceUnavailable),
        "{proved:?}"
    );
}

#[tokio::test]
async fn an_operators_run_hands_a_first_preset_with_no_diff_and_a_rehearsal_writes_none() {
    for dry_run in [true, false] {
        let http = answering(
            50,
            vec![
                ("/applied", Answer::reply(200, NOTHING_APPLIED)),
                ("/intended", Answer::reply(200, NOT_FETCHED)),
            ],
        );
        let name = format!("reconciling-run-first-{dry_run}");
        let ctx = machine(&name, Arc::clone(&http), dry_run);

        let synced = reconcile(&ctx).await;

        assert!(!synced.is_empty(), "{dry_run}");
        let (state, applied, writes) = if dry_run {
            (SyncState::SourceUnavailable, SyncApplied::Rehearsed, 0)
        } else {
            (SyncState::Waiting, SyncApplied::Written, synced.len())
        };
        assert!(
            synced
                .iter()
                .all(|one| one.state == state && one.applied.as_ref() == Some(&applied)),
            "{dry_run}: {synced:?}"
        );
        assert_eq!(asked(&http, "/apply"), writes, "{dry_run}");
        let journal = journalled(&ctx);
        assert_eq!(journal.len(), writes, "{dry_run}");
        assert!(handed_with_no_diff(&journal), "{journal:?}");
    }
}

#[tokio::test]
async fn an_operators_run_leaves_a_first_preset_unhanded_over_a_hand_edit_or_a_refusal() {
    let edit = r#"{"path":"recyclarr.yml","on_disk":"min: 0\n","preset":"min: 25\n"}"#;
    let unnamed = r#"{"path":"","on_disk":"min: 0\n","preset":"min: 25\n"}"#;
    for (name, instead, applied, journals) in [
        (
            "reconciling-run-first-edited",
            ("/edited", Answer::reply(200, edit)),
            Some(SyncApplied::Kept {
                path: "recyclarr.yml".to_owned(),
            }),
            false,
        ),
        (
            "reconciling-run-first-holding",
            ("/applied", Answer::reply(200, ANOTHER_APPLIED)),
            None,
            false,
        ),
        (
            "reconciling-run-first-apply-refused",
            ("/apply", Answer::reply(500, "")),
            Some(SyncApplied::Refused {
                why: UNANSWERED.to_owned(),
            }),
            true,
        ),
        (
            "reconciling-run-first-edit-refused",
            ("/edited", Answer::reply(500, "")),
            Some(SyncApplied::Refused {
                why: UNANSWERED.to_owned(),
            }),
            false,
        ),
        (
            "reconciling-run-first-edit-unnamed",
            ("/edited", Answer::reply(200, unnamed)),
            Some(SyncApplied::Refused {
                why: "not a path".to_owned(),
            }),
            false,
        ),
        (
            "reconciling-run-first-holding-refused",
            ("/applied", Answer::reply(500, "")),
            Some(SyncApplied::Refused {
                why: UNANSWERED.to_owned(),
            }),
            false,
        ),
    ] {
        let mut routes = vec![("/intended", Answer::reply(200, NOT_FETCHED))];
        if instead.0 != "/applied" {
            routes.push(("/applied", Answer::reply(200, NOTHING_APPLIED)));
        }
        routes.push(instead);
        let http = answering(50, routes);
        let ctx = machine(name, Arc::clone(&http), false);

        let synced = reconcile(&ctx).await;

        assert!(!synced.is_empty(), "{name}");
        assert!(
            synced.iter().all(|one| match (&one.applied, &applied) {
                (Some(SyncApplied::Refused { why }), Some(SyncApplied::Refused { why: said })) => {
                    why.contains(said.as_str())
                }
                (one, applied) => one == applied,
            } && one.state == SyncState::SourceUnavailable),
            "{name}: {synced:?}"
        );
        let journal = journalled(&ctx);
        assert_eq!(
            journal.len(),
            usize::from(journals) * synced.len(),
            "{name}"
        );
        assert!(handed_with_no_diff(&journal), "{journal:?}");
    }
}

/// Every curator `ctx` holds put back to `selection` over a hand edit: none where no
/// stack is managed.
async fn reapply(
    ctx: &Ctx,
    selection: &Selection,
) -> Option<Result<Option<crate::model::StackEdit>, String>> {
    let (_, _, fillers) = crate::seed::run::managed(ctx)?;
    super::super::reapplied(ctx, &fillers, selection).await
}

#[tokio::test]
async fn a_reapply_journals_each_diff_before_putting_the_preset_back_and_not_where_unread() {
    let edit = r#"{"path":"recyclarr.yml","on_disk":"min: 0\n","preset":"min: 25\n"}"#;
    let reapplied = format!(r#"{{"replaced":{edit},"applied":null}}"#);
    let selection = Selection::everywhere(Preset::default_preset());
    let http = answering(
        50,
        vec![
            ("/edited", Answer::reply(200, edit)),
            ("/reapply", Answer::reply(200, reapplied.clone())),
        ],
    );
    let ctx = machine("reconciling-reapply", Arc::clone(&http), false);

    let put_back = reapply(&ctx, &selection).await;

    assert!(matches!(put_back, Some(Ok(Some(_)))), "{put_back:?}");
    let put_backs = asked(&http, "/reapply");
    assert!(put_backs > 0);
    assert_eq!(journalled(&ctx).len(), put_backs);

    let unread = answering(
        50,
        vec![
            ("/edited", Answer::reply(200, edit)),
            ("/reapply", Answer::reply(200, reapplied)),
            (
                "/intended",
                Answer::reply(200, r#"{"catalogue":"unreadable","why":"no clone"}"#),
            ),
        ],
    );
    let ctx = machine("reconciling-reapply-unread", Arc::clone(&unread), false);

    let refused = reapply(&ctx, &selection).await;

    assert!(matches!(refused, Some(Err(_))), "{refused:?}");
    assert_eq!(asked(&unread, "/reapply"), 0);
    assert!(journalled(&ctx).is_empty());
}

/// `release` explained on `ctx`, as the television curator scores it.
async fn explain(ctx: &Ctx, release: &str) -> crate::model::ScoreExplained {
    let fillers = crate::seed::run::managed(ctx).map(|(_, _, fillers)| fillers);
    explained(ctx, fillers.as_ref(), MediaKind::Tv, release.to_owned()).await
}

#[tokio::test]
async fn a_release_is_explained_by_each_format_it_matches_against_its_profile() {
    for (score, matched, total, standing) in [
        (
            1_700,
            r#"{"formats":["WEB Tier 01","Mine"],"profile":4}"#,
            1_650,
            ScoreStanding::Taken,
        ),
        (
            1_700,
            r#"{"formats":["Mine"],"profile":4}"#,
            -50,
            ScoreStanding::BelowMinimum,
        ),
        (
            12_000,
            r#"{"formats":["WEB Tier 01","Unscored"],"profile":4}"#,
            12_000,
            ScoreStanding::AtCutoff,
        ),
        (
            1_700,
            r#"{"formats":["Mine"],"profile":null}"#,
            0,
            ScoreStanding::Unprofiled,
        ),
    ] {
        let http = answering(score, vec![("/matched", Answer::reply(200, matched))]);
        let ctx = machine("explaining", http, false);

        let explained = explain(&ctx, "Show.S01E01.1080p.WEB-DL").await;

        assert_eq!(explained.total, total, "{explained:?}");
        assert_eq!(explained.standing, standing, "{explained:?}");
        assert!(explained.why.is_none(), "{explained:?}");
        assert!(explained.curator.is_some());
    }
}

#[tokio::test]
async fn a_release_that_cannot_be_explained_says_why() {
    for (name, instead, why) in [
        (
            "explaining-formats-down",
            ("/custom_formats", Answer::reply(500, "down")),
            "did not answer",
        ),
        (
            "explaining-matched-down",
            ("/matched", Answer::reply(500, "down")),
            "did not answer",
        ),
        (
            "explaining-unsupported",
            (
                "/custom_formats",
                Answer::served(
                    500,
                    crate::ports::http::PROBLEM,
                    r#"{"type": "unsupported", "detail": "not this release"}"#,
                ),
            ),
            "does not read its custom formats",
        ),
    ] {
        let ctx = machine(name, answering(50, vec![instead]), false);

        let explained = explain(&ctx, "Show.S01E01").await;

        assert_eq!(explained.standing, ScoreStanding::Unknown, "{name}");
        assert!(
            explained
                .why
                .as_deref()
                .is_some_and(|said| said.contains(why)),
            "{name}: {explained:?}"
        );
    }
    let unasked = crate::test_support::syncing::machine(
        "explaining-unasked",
        answering(50, Vec::new()),
        false,
    );
    let storeless = machine("explaining-unmasked", answering(50, Vec::new()), false);
    let _ = std::fs::write(
        crate::settings::secrets_at(&storeless).unwrap_or_default(),
        "not a store",
    );
    for (ctx, why) in [
        (&unasked, "cannot be asked yet"),
        (&storeless, "nothing the curator answers can be shown"),
    ] {
        let explained = explain(ctx, "Show.S01E01").await;
        assert!(
            explained
                .why
                .as_deref()
                .is_some_and(|said| said.contains(why)),
            "{explained:?}"
        );
    }
    let nobody = explained(&unasked, None, MediaKind::Movies, "Film.2024".to_owned()).await;
    assert!(nobody
        .why
        .as_deref()
        .is_some_and(|said| said.contains("no curator files movies")));
}
