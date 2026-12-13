//! A curator whose sync holds no preset for it yet: handed its first by a seed or an
//! operator's run, journalled with its diff or as unread, and refused, kept or rehearsed
//! where the sync says so.

use super::*;

/// Every curator `ctx` holds, proved.
async fn prove(ctx: &Ctx) -> Vec<QualitySync> {
    let Some((_, _, fillers)) = crate::seed::run::managed(ctx) else {
        return Vec::new();
    };
    super::super::super::proved(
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
async fn a_seed_handing_a_sync_its_first_preset_journals_its_diff_in_the_seeds_own_run() {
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
    assert!(journalled(&ctx, crate::quality::OPERATION).is_empty());
    let journal = journalled(&ctx, crate::seed::OPERATION);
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
    let journal = journalled(&ctx, crate::seed::OPERATION);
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
    assert!(journalled(&ctx, crate::seed::OPERATION).is_empty());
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
        let journal = journalled(&ctx, crate::quality::OPERATION);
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
        let journal = journalled(&ctx, crate::quality::OPERATION);
        assert_eq!(
            journal.len(),
            usize::from(journals) * synced.len(),
            "{name}"
        );
        assert!(handed_with_no_diff(&journal), "{journal:?}");
    }
}
