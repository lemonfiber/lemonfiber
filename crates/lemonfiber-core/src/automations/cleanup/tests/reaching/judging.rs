//! What library cleanup does not know, and so draws no plan from.

use super::*;

/// What the recorder keeps of itself on `ctx`'s machine, written as `kept`.
pub(super) fn recorder(ctx: &Ctx, kept: &serde_json::Value) {
    let at = crate::app::targets::layout(ctx).map(|paths| paths.playback().join("recorder.json"));
    assert!(std::fs::write(at.unwrap_or_default(), kept.to_string()).is_ok());
}

/// Why no plan is drawn on `ctx`'s machine, or nothing where one is.
pub(super) async fn refused(ctx: &Ctx) -> Option<String> {
    let problem = cleaned(ctx, CleanupAction::Plan).await.err()?;
    assert_eq!(problem.code, NO_WATCH_DATA);
    problem.detail.clone()
}

/// When a plan can be drawn again where the record is not known to be whole until `at`.
pub(super) fn from(ctx: &Ctx, at: u64) -> String {
    let idle = u64::from(crate::settings::cleanup_idle_days(ctx));
    crate::instant::Instant::from_seconds(at / DAY * DAY + (idle + 1) * DAY).said()
}

#[tokio::test]
async fn no_plan_is_drawn_while_any_of_the_idle_days_was_not_recorded() {
    let http = holding(8_000_000_000, Deletion::Deleted);
    let (_project, ctx) = stack("cleanup-unheard", http, 200);
    assert_eq!(refused(&ctx).await, None);
    let now = ctx.stamp().seconds();
    let ago = |days: u64| now - days * DAY;
    let stretch = |until: u64| serde_json::json!([{ "from": 0, "until": until }]);
    for (kept, why) in [
        (
            serde_json::json!({}),
            "does not hear the media server now".to_owned(),
        ),
        (
            serde_json::json!({ "answered": now, "unanswered": true, "done": true }),
            "does not hear the media server now".to_owned(),
        ),
        (
            serde_json::json!({ "answered": ago(3), "done": true }),
            crate::instant::Instant::from_seconds(ago(3)).said(),
        ),
        (
            serde_json::json!({ "answered": now, "unheard": stretch(ago(190)) }),
            "a plan can be drawn once the backfill is done".to_owned(),
        ),
        (
            serde_json::json!({ "answered": now, "done": true, "unheard": stretch(ago(9)) }),
            from(&ctx, ago(9)),
        ),
        (
            serde_json::json!({ "answered": now, "done": true, "unsure": ago(7) }),
            from(&ctx, ago(7)),
        ),
        (
            serde_json::json!({ "answered": now, "done": true, "heard": { "2020-01-01": ago(5) } }),
            from(&ctx, ago(5)),
        ),
        (
            serde_json::json!({ "answered": now, "done": true, "forgetting": true }),
            "a deletion of the viewing history was cut off".to_owned(),
        ),
    ] {
        recorder(&ctx, &kept);
        let said = refused(&ctx).await.unwrap_or_default();
        assert!(said.contains(&why), "{kept}: {said}");
    }
    let past = serde_json::json!({
        "answered": now, "done": true, "unsure": ago(182), "unheard": stretch(ago(190)),
    });
    recorder(&ctx, &past);
    assert_eq!(refused(&ctx).await, None);
}

#[tokio::test]
async fn a_proof_older_than_two_days_draws_no_plan() {
    let http = holding(8_000_000_000, Deletion::Deleted);
    let (_project, ctx) = stack("cleanup-proof-aged", http, 200);
    let at = crate::app::targets::layout(&ctx).map(|paths| paths.playback().join("proved.json"));
    let at = at.unwrap_or_default();
    for (days, draws) in [(2, true), (3, false)] {
        let checked = ctx.stamp().seconds() - days * DAY;
        let proved = format!(r#"{{"checked":{checked},"came_to":{{"state":"working"}}}}"#);
        assert!(std::fs::write(&at, proved).is_ok());
        let said = refused(&ctx).await;
        assert_eq!(said.is_none(), draws, "{days}: {said:?}");
        assert!(said.is_none_or(|said| said.contains("was last proved ")));
    }
}

/// A play of `item` heard `ago` days back on `ctx`'s machine, beside what is there.
fn beside(ctx: &Ctx, ago: u64, item: &serde_json::Value) {
    let heard = ctx.stamp().earlier(ago * DAY);
    let day = heard.day().map(|day| day.to_string()).unwrap_or_default();
    let days = crate::app::targets::layout(ctx).map(|paths| paths.playback().join("days"));
    let kept = serde_json::json!({
        "plays": { "s2": {
            "started": heard, "heard": heard, "account": "ana", "item": item, "seconds": 60,
        } },
        "totals": { "plays": 1, "seconds": 60 },
    });
    let file = days.unwrap_or_default().join(format!("{day}.json"));
    assert!(std::fs::write(file, kept.to_string()).is_ok());
}

/// The one a play was of is the one the media server said when it played: one it did not place
/// keeps what it could be, and the whole plan where that cannot be told.
#[tokio::test]
async fn a_recent_play_that_was_not_placed_keeps_its_title_or_the_whole_plan() {
    for (name, item, draws, matches) in [
        (
            "cleanup-unplaced-named",
            serde_json::json!({ "id": "m2", "title": "the matrix (1999)", "medium": "film" }),
            true,
            false,
        ),
        (
            "cleanup-unplaced-unknown",
            serde_json::json!({ "id": "m2", "title": "Matrix, De", "medium": "film" }),
            false,
            false,
        ),
        (
            "cleanup-unplaced-song",
            serde_json::json!({ "id": "m2", "title": "Matrix, De", "medium": "other" }),
            true,
            true,
        ),
    ] {
        let http = holding(8_000_000_000, Deletion::Deleted);
        let (_project, ctx) = stack(name, Arc::clone(&http), 200);
        beside(&ctx, 6, &item);
        let said = refused(&ctx).await;
        assert_eq!(said.is_none(), draws, "{name}: {said:?}");
        let again = from(&ctx, ctx.stamp().seconds() - 6 * DAY);
        assert!(
            said.is_none_or(|said| said.contains(&again) && !said.contains("Matrix")),
            "{name}"
        );
        assert_eq!(!drawn(&ctx).await.is_empty(), matches, "{name}");
        assert!(!http.asked_for(media::serve("title")), "{name}");
    }
}

/// An id is never gone by: a play kept without what the media server placed it as places
/// nothing, though the server would answer its id now.
#[tokio::test]
async fn an_old_play_that_was_never_placed_chooses_nothing_by_its_id() {
    let http = holding(8_000_000_000, Deletion::Deleted);
    let (_project, ctx) = stack("cleanup-id-alone", http, 200);
    let item = serde_json::json!({ "id": PLAYED, "title": "The Matrix", "medium": "film" });
    beside(&ctx, 200, &item);
    let planned = asked(&ctx, CleanupAction::Plan).await;
    assert_eq!(planned.map(|report| report.nothing_matches), Ok(true));
}

/// A file journalled once the history its plan was drawn from is gone says nothing of when it
/// was played.
#[tokio::test]
async fn a_file_deleted_after_the_history_was_is_journalled_without_its_last_play() {
    let http = holding(8_000_000_000, Deletion::Deleted);
    let (_project, ctx) = stack("cleanup-journal-after", http, 200);
    let plan = asked(&ctx, CleanupAction::Plan).await.ok();
    let plan = plan.and_then(|report| report.plan);
    let plan = plan.unwrap_or_else(|| unreachable!("the film is a candidate"));
    for (deletions, says) in [(1, false), (0, true)] {
        for title in &plan.titles {
            let kept = super::super::super::applying::journalled(&ctx, (&plan, deletions), title);
            assert!(kept.is_ok());
        }
        let journal = journalled(&ctx);
        assert!(journal.contains("The Matrix"), "{journal}");
        assert_eq!(journal.contains("last_played"), says, "{journal}");
    }
}
