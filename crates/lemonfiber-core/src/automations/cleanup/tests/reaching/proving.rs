//! Proving cleanup on a stack read whole, and on one some of it cannot be read of.

use std::sync::Arc;

use lemonfiber_contract::wire::Kind as Refusing;

use super::{answering_first, asked, holding, moving, serving, stack};
use crate::app::{CleanupAction, Ctx};
use crate::error::codes::cleanup::NO_WATCH_DATA;
use crate::instant::DAY;
use crate::model::{AutomationKind, CleanupState, ProofState};
use crate::ports::service::{CuratorId, Deletion, FoundItem};
use crate::test_support::adapted::{refused, unavailable};
use crate::test_support::{curators, media, requests};

/// What proving cleanup on `ctx` came to, and why where it did not work.
async fn proved(ctx: &Ctx) -> Option<(ProofState, Option<String>)> {
    asked(ctx, CleanupAction::Prove)
        .await
        .ok()
        .map(|report| (report.proof.state, report.proof.why))
}

#[tokio::test]
async fn a_stack_read_whole_proves_cleanup_working_and_lists_it_among_the_automations() {
    let (_project, ctx) = stack(
        "cleanup-proved",
        holding(8_000_000_000, Deletion::Deleted),
        200,
    );
    assert_eq!(proved(&ctx).await, Some((ProofState::Working, None)));
    let listed = crate::automations::listed(&ctx).await.ok();
    assert!(
        listed.is_some_and(|report| report.automations.iter().any(|automation| {
            automation.kind == AutomationKind::Cleanup
                && automation.name == crate::PRODUCT
                && automation.proof.state == ProofState::Working
        }))
    );
}

#[tokio::test]
async fn a_curator_answering_short_leaves_cleanup_unproven_and_one_not_answering_unknown() {
    for (name, answer, state, why) in [
        (
            "cleanup-curator-unsupported",
            refused(Refusing::Unsupported),
            ProofState::Unproven,
            "'s adapter does not answer the files it holds",
        ),
        (
            "cleanup-curator-unauthorised",
            refused(Refusing::Unauthorised),
            ProofState::Unproven,
            " refused the key lemonfiber holds for it",
        ),
        (
            "cleanup-curator-silent",
            unavailable(),
            ProofState::Unknown,
            " did not answer: ",
        ),
    ] {
        let http = answering_first(
            vec![(curators::curating(curators::FILM, "library"), answer)],
            8_000_000_000,
            Deletion::Deleted,
        );
        let (_project, ctx) = stack(name, http, 200);
        let came_to = proved(&ctx).await;
        assert_eq!(
            came_to.as_ref().map(|(came, _)| *came),
            Some(state),
            "{name}"
        );
        assert!(
            came_to
                .and_then(|(_, said)| said)
                .is_some_and(|said| said.contains(why)),
            "{name}"
        );
    }
}

#[tokio::test]
async fn a_curator_whose_key_is_gone_cannot_be_asked_and_cleanup_is_not_known_to_work() {
    let (_project, ctx) = stack(
        "cleanup-curator-unkeyed",
        holding(8_000_000_000, Deletion::Deleted),
        200,
    );
    if let Some(key) = curators::TELEVISION.key_at(&ctx) {
        let _ = std::fs::remove_file(key);
    }
    let came_to = proved(&ctx).await;
    assert_eq!(
        came_to.as_ref().map(|(came, _)| *came),
        Some(ProofState::Unknown)
    );
    assert!(
        came_to
            .and_then(|(_, said)| said)
            .is_some_and(|said| said.ends_with(" could not be asked"))
    );
}

#[tokio::test]
async fn a_record_of_playback_not_proved_leaves_cleanup_unproven_saying_why() {
    let (_project, ctx) = stack(
        "cleanup-playback-unproven",
        holding(8_000_000_000, Deletion::Deleted),
        200,
    );
    if let Some(at) = crate::app::targets::layout(&ctx).map(|paths| paths.playback()) {
        let _ = std::fs::write(
            at.join("proved.json"),
            r#"{"checked":1,"came_to":{"state":"unproven","why":"the media server said no"}}"#,
        );
    }
    assert_eq!(
        proved(&ctx).await,
        Some((
            ProofState::Unproven,
            Some("the record of playback is not proved: the media server said no".to_owned())
        ))
    );
}

#[tokio::test]
async fn what_cannot_be_read_or_asked_leaves_cleanup_not_known_to_work_saying_which() {
    let unread = |ctx: &Ctx| {
        if let Some(at) = crate::app::targets::layout(ctx).map(|paths| paths.playback()) {
            let _ = std::fs::write(at.join("recorder.json"), "not a record");
        }
    };
    let unkeyed = |ctx: &Ctx| {
        if let Some(key) = media::key_at(ctx) {
            let _ = std::fs::remove_file(key);
        }
    };
    let untouched = |_: &Ctx| {};
    for (name, first, made, why) in [
        (
            "cleanup-record-unread",
            Vec::new(),
            &unread as &dyn Fn(&Ctx),
            "the record of playback could not be read",
        ),
        (
            "cleanup-server-unkeyed",
            Vec::new(),
            &unkeyed,
            "the media server did not answer which title a play was of",
        ),
        (
            "cleanup-requests-failing",
            vec![(requests::intake("requests"), unavailable())],
            &untouched,
            "the request service did not answer what the household asked for: ",
        ),
    ] {
        let http = answering_first(first, 8_000_000_000, Deletion::Deleted);
        let (_project, ctx) = stack(name, http, 200);
        made(&ctx);
        let came_to = proved(&ctx).await;
        assert_eq!(
            came_to.as_ref().map(|(came, _)| *came),
            Some(ProofState::Unknown),
            "{name}"
        );
        assert!(
            came_to
                .and_then(|(_, said)| said)
                .is_some_and(|said| said.starts_with(why)),
            "{name}"
        );
    }
}

#[tokio::test]
async fn plays_the_media_server_no_longer_places_or_never_named_choose_nothing() {
    let (_project, ctx) = stack(
        "cleanup-unplaced",
        serving(
            8_000_000_000,
            Deletion::Deleted,
            crate::automations::fixtures::answered(&serde_json::Value::Null),
        ),
        200,
    );
    if let Some(at) = crate::app::targets::layout(&ctx).map(|paths| paths.playback()) {
        let heard = ctx.stamp().seconds().saturating_sub(300 * DAY);
        let day = crate::instant::Instant::from_seconds(heard)
            .day()
            .map(|day| day.to_string())
            .unwrap_or_default();
        let _ = std::fs::write(
            at.join("days").join(format!("{day}.json")),
            serde_json::json!({
                "plays": { "s2": {
                    "started": heard,
                    "heard": heard,
                    "furthest": 60,
                    "runtime": 8160,
                    "seconds": 60,
                } },
                "totals": { "plays": 1, "seconds": 60 },
            })
            .to_string(),
        );
    }
    let planned = asked(&ctx, CleanupAction::Plan).await;
    assert_eq!(
        planned.map(|report| (report.plan.is_none(), report.nothing_matches)),
        Ok((true, true))
    );
}

#[tokio::test]
async fn a_request_service_that_cannot_be_asked_refuses_the_plan_naming_it() {
    let only = [curators::FILM, curators::TELEVISION, curators::MUSIC];
    let http = holding(8_000_000_000, Deletion::Deleted);
    let (_project, ctx) = moving("cleanup-requests-unasked", Arc::clone(&http), 200, &only);
    let refused = super::super::super::answered(&ctx, CleanupAction::Plan).await;
    assert_eq!(
        refused.err().map(|problem| (problem.code, problem.detail)),
        Some((
            NO_WATCH_DATA,
            Some("the request service did not answer what the household asked for".to_owned())
        ))
    );
}

#[tokio::test]
async fn a_stack_with_no_request_service_and_a_music_curator_still_draws_its_plan() {
    let only = [curators::FILM, curators::TELEVISION, curators::MUSIC];
    let http = holding(8_000_000_000, Deletion::Deleted);
    let (_project, mut ctx) = moving("cleanup-no-requests", Arc::clone(&http), 200, &only);
    ctx.settings.unmanaged = vec![(
        requests::REQUESTS.plugin.to_owned(),
        "the household asks elsewhere".to_owned(),
    )];
    assert_eq!(
        asked(&ctx, CleanupAction::Plan)
            .await
            .map(|report| report.plan.is_some()),
        Ok(true)
    );
    assert!(!http.asked_for(requests::intake("requests")));
}

#[tokio::test]
async fn a_title_another_film_or_one_holding_no_file_is_passed_over() {
    let found = [
        FoundItem {
            id: CuratorId::integer(8),
            title: "Another".to_owned(),
            year: Some(2001),
            monitored: true,
            has_file: Some(true),
            reference: Some(1),
        },
        FoundItem {
            id: CuratorId::integer(9),
            title: "The Matrix".to_owned(),
            year: Some(1999),
            monitored: true,
            has_file: Some(false),
            reference: Some(603),
        },
    ];
    let http = answering_first(
        vec![(
            curators::curating(curators::FILM, "library"),
            crate::automations::fixtures::answered(&serde_json::json!(found)),
        )],
        8_000_000_000,
        Deletion::Deleted,
    );
    let (_project, ctx) = stack("cleanup-passed-over", Arc::clone(&http), 200);
    assert_eq!(
        asked(&ctx, CleanupAction::Plan)
            .await
            .map(|report| report.nothing_matches),
        Ok(true)
    );
    assert!(!http.asked_for(curators::curating(curators::FILM, "files")));
    assert!(http.asked_for(media::serve("title")));
}

#[tokio::test]
async fn a_rehearsed_plan_or_proof_keeps_nothing() {
    let (_project, ctx) = stack(
        "cleanup-rehearsed-kept",
        holding(8_000_000_000, Deletion::Deleted),
        200,
    );
    let mut rehearsing = ctx.clone();
    rehearsing.dry_run = true;

    assert_eq!(
        asked(&rehearsing, CleanupAction::Plan)
            .await
            .map(|report| (report.state, report.plan.is_some())),
        Ok((CleanupState::DryRun, true))
    );
    assert_eq!(
        proved(&rehearsing).await.map(|(came, _)| came),
        Some(ProofState::Unproven)
    );
    let shown = asked(&ctx, CleanupAction::Show).await;
    assert_eq!(
        shown.map(|report| (report.plan.is_none(), report.proof.checked)),
        Ok((true, None))
    );
}
