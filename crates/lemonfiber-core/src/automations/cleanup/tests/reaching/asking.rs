//! What the media server itself keeps of when a title was last played, asked where the record
//! may be missing a play.

use super::judging::{from, recorder, refused};
use super::*;
use crate::model::ProofState;
use crate::ports::service::EpisodeNumbers;

/// A stack whose film was played 200 days ago and whose recorder heard nothing until nine days
/// ago, its media server answering `said` of when the film was last played.
fn doubted(name: &str, said: Option<Answer>) -> (Scratch, Ctx, Arc<Fake>) {
    let first = said
        .into_iter()
        .map(|said| (media::serve("last_played"), said))
        .collect();
    let http = answering_first(first, 8_000_000_000, Deletion::Deleted);
    let (project, ctx) = stack(name, Arc::clone(&http), 200);
    let now = ctx.stamp().seconds();
    recorder(
        &ctx,
        &serde_json::json!({
            "answered": now, "done": true, "unheard": [{ "from": 0, "until": now - 9 * DAY }],
        }),
    );
    (project, ctx, http)
}

/// What a media server speaking for `accounts` keeps of the film, last played by each of
/// `plays` that many days before `now`.
fn kept(now: u64, accounts: &[&str], plays: &[(&str, u64)]) -> serde_json::Value {
    let plays: Vec<_> = plays
        .iter()
        .map(|(account, ago)| serde_json::json!({ "account": account, "at": now - ago * DAY, "by_name": false }))
        .collect();
    serde_json::json!({ "accounts": accounts, "whole": true, "episodes": [], "plays": plays })
}

/// `said` with what stands at `place` being `to`.
fn with(mut said: serde_json::Value, place: &str, to: bool) -> serde_json::Value {
    if let Some(held) = said.pointer_mut(place) {
        *held = to.into();
    }
    said
}

/// The moment every machine of these tests stands at.
fn now() -> u64 {
    crate::test_support::a_context().build().stamp().seconds()
}

#[tokio::test]
async fn a_stretch_nobody_listened_in_costs_nothing_where_the_server_holds_no_play_in_it() {
    let said = kept(now(), &["ana", "bo"], &[("ana", 200)]);
    let (_project, ctx, http) = doubted(
        "cleanup-borne-out",
        Some(answered(&serde_json::json!([said]))),
    );
    let planned = asked(&ctx, CleanupAction::Plan).await.ok();
    let plan = planned.and_then(|report| report.plan);
    let plan = plan.unwrap_or_else(|| unreachable!("the film is a candidate"));
    assert!(plan.held_back.is_empty(), "{:?}", plan.held_back);
    let limit = plan.limit.as_deref().unwrap_or_default();
    assert!(limit.contains("leaves no trace"), "{limit}");
    let told = media::served(&http.requests(), "last_played");
    assert_eq!(
        told,
        [serde_json::json!({ "titles": [
            { "kind": "movies", "reference": REFERENCE, "title": "The Matrix" },
        ] })]
    );

    let applied = asked(&ctx, CleanupAction::Apply { id: plan.id }).await;
    assert!(applied.is_ok(), "{applied:?}");
    let told = media::served(&http.requests(), "last_played");
    assert_eq!(told.len(), 2, "asked again before anything is deleted");
}

/// One of an item the server holds only by the title's name keeps it as well.
#[tokio::test]
async fn a_play_the_server_holds_within_the_idle_days_keeps_the_title() {
    let said = kept(now(), &["ana", "bo"], &[("ana", 200), ("bo", 30)]);
    let said = with(said, "/plays/1/by_name", true);
    let (_project, ctx, http) = doubted(
        "cleanup-played-meanwhile",
        Some(answered(&serde_json::json!([said]))),
    );
    let planned = asked(&ctx, CleanupAction::Plan).await;
    assert_eq!(
        planned.map(|report| (report.plan, report.nothing_matches)),
        Ok((None, true))
    );
    assert!(!http.asked_for(curators::curating(curators::FILM, "delete_files")));
}

/// A later play than the record holds, itself past the idle days, is the one a plan says.
#[tokio::test]
async fn a_plan_says_the_last_play_the_server_holds_where_that_is_later() {
    let said = kept(now(), &["ana", "bo"], &[("ana", 200), ("bo", 190)]);
    let (_project, ctx, _) = doubted(
        "cleanup-later-play",
        Some(answered(&serde_json::json!([said]))),
    );
    let plan = asked(&ctx, CleanupAction::Plan).await.ok();
    let titles = plan.and_then(|report| report.plan).map(|plan| plan.titles);
    let last: Vec<u64> = titles
        .iter()
        .flatten()
        .flat_map(|title| &title.candidates)
        .map(|candidate| candidate.evidence.last_played.seconds())
        .collect();
    assert_eq!(last, [now() - 190 * DAY]);
}

/// A title whose last play cannot be told is never proposed: an account missing from the
/// answer, a play the server let go of or holds as older than it was heard, a title it does not
/// hold, and a server that does not answer.
#[tokio::test]
async fn what_the_server_does_not_say_draws_no_plan_and_names_the_stretch_and_the_day() {
    let whole = "does not say when each account last played it";
    let unread = with(kept(now(), &["ana"], &[("ana", 200)]), "/whole", false);
    let by_name = with(
        kept(now(), &["ana"], &[("ana", 200)]),
        "/plays/0/by_name",
        true,
    );
    for (name, said, why) in [
        (
            "cleanup-account-gone",
            Some(serde_json::json!([kept(now(), &["bo"], &[("ana", 200)])])),
            whole,
        ),
        (
            "cleanup-marked-unplayed",
            Some(serde_json::json!([kept(
                now(),
                &["ana", "bo"],
                &[("bo", 190)]
            )])),
            whole,
        ),
        (
            "cleanup-server-put-back",
            Some(serde_json::json!([kept(now(), &["ana"], &[("ana", 300)])])),
            whole,
        ),
        (
            "cleanup-not-held",
            Some(serde_json::json!([null])),
            "holds no title by its catalogue reference",
        ),
        (
            "cleanup-by-name-alone",
            Some(serde_json::json!([by_name])),
            whole,
        ),
        (
            "cleanup-one-account-unread",
            Some(serde_json::json!([unread])),
            whole,
        ),
        (
            "cleanup-short-answer",
            Some(serde_json::json!([])),
            "could not be asked when it was last played",
        ),
        (
            "cleanup-unanswered",
            None,
            "could not be asked when it was last played",
        ),
    ] {
        let (_project, ctx, _) = doubted(name, said.as_ref().map(answered));
        let refusal = refused(&ctx).await.unwrap_or_default();
        let until = crate::instant::Instant::from_seconds(now() - 9 * DAY).said();
        for part in [
            why,
            &format!("nobody listened to the media server until {until}"),
            &from(&ctx, now() - 9 * DAY),
        ] {
            assert!(refusal.contains(part), "{name}: {part} in {refusal}");
        }
        assert!(!refusal.contains("ana"), "{name}: {refusal}");
        let proved = asked(&ctx, CleanupAction::Prove).await.ok();
        assert!(
            proved.is_some_and(|report| report.proof.state != ProofState::Working),
            "{name}"
        );
    }
}

/// Two episodes, the media server holding only the first: that one is chosen, the other named
/// as left out beside why.
#[tokio::test]
async fn an_episode_the_server_does_not_hold_is_left_out_and_said_beside_the_plan() {
    let numbers = |number: u32| serde_json::json!({ "season": 1, "number": number });
    let ago = now() - 200 * DAY;
    let said = serde_json::json!({
        "accounts": ["ana"],
        "whole": true,
        "episodes": [numbers(1)],
        "plays": [
            { "account": "ana", "episode": numbers(1), "at": ago },
            { "account": "ana", "episode": numbers(2), "at": ago },
        ],
    });
    let series = vec![FoundItem {
        id: CuratorId::integer(8),
        title: "Night Shift".to_owned(),
        year: None,
        monitored: true,
        has_file: Some(true),
        reference: Some(REFERENCE),
    }];
    let file = |number: u32| CuratedFile {
        id: CuratorId::integer(80 + i64::from(number)),
        episodes: vec![EpisodeNumbers { season: 1, number }],
        path: format!("/data/media/tv/Night Shift/{number}.mkv"),
        size: 1,
    };
    let first = vec![
        (
            media::serve("last_played"),
            answered(&serde_json::json!([said])),
        ),
        curators::answering(curators::TELEVISION, "library", &series),
        curators::answering(curators::TELEVISION, "files", &vec![file(1), file(2)]),
        curators::answering(curators::FILM, "library", &Vec::<FoundItem>::new()),
    ];
    let http = answering_first(first, 1, Deletion::Deleted);
    let (_project, ctx) = stack("cleanup-episodes", http, 200);
    let unheard = serde_json::json!([{ "from": now() - 12 * DAY, "until": now() - 9 * DAY }]);
    recorder(
        &ctx,
        &serde_json::json!({ "answered": now(), "done": true, "unheard": unheard }),
    );
    let day = crate::instant::Instant::from_seconds(ago).day();
    let day = day.map(|day| day.to_string()).unwrap_or_default();
    let days = crate::app::targets::layout(&ctx).map(|paths| paths.playback().join("days"));
    let episode = |number: u32| {
        serde_json::json!({
            "started": ago, "heard": ago, "account": "ana", "reference": REFERENCE, "seconds": 60,
            "item": {
                "id": format!("e{number}"), "title": "Dusk", "series": "Night Shift",
                "episode": numbers(number), "medium": "episode",
            },
        })
    };
    let kept = serde_json::json!({
        "plays": { "s1": episode(1), "s2": episode(2) }, "totals": { "plays": 2, "seconds": 120 },
    });
    let file = days.unwrap_or_default().join(format!("{day}.json"));
    assert!(std::fs::write(file, kept.to_string()).is_ok());

    let planned = asked(&ctx, CleanupAction::Plan).await.ok();
    let plan = planned.and_then(|report| report.plan);
    let plan = plan.unwrap_or_else(|| unreachable!("the first episode is a candidate"));
    let files: Vec<&str> = plan
        .titles
        .iter()
        .flat_map(|title| &title.candidates)
        .map(|candidate| candidate.file.path.as_str())
        .collect();
    assert_eq!(files, ["/data/media/tv/Night Shift/1.mkv"]);
    assert_eq!(plan.held_back.len(), 1);
    let held_back = plan.held_back.first().cloned();
    let held_back = held_back.unwrap_or_else(|| unreachable!("one is left out"));
    assert_eq!(held_back.titles, ["Night Shift"]);
    let since = crate::instant::Instant::from_seconds(now() - 12 * DAY).said();
    assert!(
        held_back.why.contains(&format!("from {since} until ")),
        "{}",
        held_back.why
    );
    assert_eq!(held_back.from.said(), from(&ctx, now() - 9 * DAY));
}

/// A media server that is not running says nothing of a play the record may be missing.
#[tokio::test]
async fn a_media_server_that_is_not_there_draws_no_plan_where_a_play_may_be_missing() {
    let (_project, mut ctx, _) = doubted("cleanup-server-gone", None);
    ctx.seams.engine = Arc::new(crate::test_support::adapted::running(&MOVED));

    let why = refused(&ctx).await.unwrap_or_default();

    assert!(why.contains("the media server could not be asked"), "{why}");
}
