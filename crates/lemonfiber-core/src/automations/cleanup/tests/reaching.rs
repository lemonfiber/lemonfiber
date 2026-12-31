//! Library cleanup on a stack whose media server records playback and whose curators answer
//! the files they hold, each asked over its contract.

use std::sync::Arc;

use lemonfiber_contract::capabilities::library::curate;
use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::scratch::Scratch;

use super::super::answered as cleaned;
use super::super::pressing::ready as told_ready;
use crate::app::{CleanupAction, Ctx, Outcome};
use crate::automations::fixtures::{answered, ready};
use crate::automations::playback::SESSIONS;
use crate::config::Settings;
use crate::error::codes::automation::HISTORY_LEFT;
use crate::error::codes::cleanup::{HELD, NO_SUCH_PLAN, NO_WATCH_DATA, PLAN_CHANGED};
use crate::error::Code;
use crate::instant::DAY;
use crate::model::{Cleaned, CleanupReport, CleanupState};
use crate::ports::service::{
    CuratedFile, CuratorId, DeletedFile, Deletion, FoundItem, Holds, Item, ItemDetail, Medium,
};
use crate::test_support::adapted::Adapted;
use crate::test_support::{curators, media, requests};

mod applying;
mod asking;
mod judging;
mod proving;

/// The media server's id of the film played.
const PLAYED: &str = "m1";

/// The film's `TMDB` id.
const REFERENCE: i64 = 603;

/// The curator's id of the film.
const TITLE: i64 = 7;

/// The curator's id of the film's one file.
const FILE: i64 = 70;

/// The curators and the request service, each moved into its plugin.
const MOVED: [Adapted; 3] = [curators::FILM, curators::TELEVISION, requests::REQUESTS];

/// A machine with nothing installed yet, its settings beside an env file.
fn machine(name: &str) -> (Scratch, Ctx) {
    let project = Scratch::new(name);
    let env = project.join("config").join(".env");
    let _ = std::fs::create_dir_all(project.join("config"));
    let _ = std::fs::write(&env, "");
    let ctx = crate::test_support::a_context()
        .settings(Settings {
            env_file: Some(env),
            stack_dir: Some(project.join("data").join("stack")),
            ..Settings::default()
        })
        .build();
    (project, ctx)
}

/// A machine whose media server records playback and whose curators answer their files,
/// each answering as `http` does, the film played once `ago` days back and finished.
fn stack(name: &str, http: Arc<Fake>, ago: u64) -> (Scratch, Ctx) {
    moving(name, http, ago, &MOVED)
}

/// The same, with only `moved` moved into their plugins and running.
fn moving(name: &str, http: Arc<Fake>, ago: u64, moved: &[Adapted]) -> (Scratch, Ctx) {
    let (project, ctx) = machine(name);
    let mut ctx = media::reaching(ctx).with_http(http);
    for one in moved {
        one.moved_in(&ctx);
    }
    ctx.seams.engine =
        Arc::new(crate::test_support::adapted::running(moved).alongside(media::running()));
    declaring(&ctx);
    played(&ctx, ago);
    (project, ctx)
}

/// Each adapter on `ctx`'s machine declaring the minor cleanup asks of it.
fn declaring(ctx: &Ctx) {
    let register =
        crate::app::plugins::read(ctx).unwrap_or_else(|_| crate::plugin::Register::empty());
    let mut rewritten = crate::plugin::Register::empty();
    for one in register.installed() {
        let mut one = one.clone();
        for placed in &mut one.services {
            let (capability, minor) = if placed.service == media::ADAPTER {
                (serve::CAPABILITY, SESSIONS.since().unwrap_or_default())
            } else if [curators::FILM.adapter, curators::TELEVISION.adapter]
                .contains(&placed.service.as_str())
            {
                (curate::CAPABILITY, 9)
            } else {
                continue;
            };
            placed
                .speaks
                .retain(|spoken| !spoken.starts_with(capability));
            placed.speaks.push(format!("{capability}@1.{minor}"));
        }
        let _ = rewritten.record(one);
    }
    let _ = crate::app::record::keep(crate::app::plugins::kept_at(ctx).as_deref(), &rewritten);
}

/// The film played on `ctx`'s machine `ago` days back by one member who finished it, the
/// record of playback proved.
fn played(ctx: &Ctx, ago: u64) {
    let Some(at) = crate::app::targets::layout(ctx).map(|paths| paths.playback()) else {
        return;
    };
    let heard = ctx.stamp().seconds().saturating_sub(ago * DAY);
    let day = crate::instant::Instant::from_seconds(heard)
        .day()
        .map(|day| day.to_string())
        .unwrap_or_default();
    let _ = std::fs::create_dir_all(at.join("days"));
    let now = ctx.stamp().seconds();
    let recorder = serde_json::json!({ "answered": now, "done": true });
    let _ = std::fs::write(at.join("recorder.json"), recorder.to_string());
    let _ = std::fs::write(
        at.join("proved.json"),
        format!(r#"{{"checked":{now},"came_to":{{"state":"working"}}}}"#),
    );
    let _ = std::fs::write(
        at.join("days").join(format!("{day}.json")),
        serde_json::json!({
            "plays": { "s1": {
                "started": heard,
                "heard": heard,
                "account": "ana",
                "item": { "id": PLAYED, "title": "The Matrix", "medium": "film" },
                "reference": REFERENCE,
                "furthest": 8000,
                "runtime": 8160,
                "seconds": 8000,
            } },
            "totals": { "plays": 1, "seconds": 8000 },
        })
        .to_string(),
    );
}

/// The film as the media server holds it.
fn detail() -> ItemDetail {
    ItemDetail {
        item: Item {
            id: PLAYED.to_owned(),
            title: "The Matrix".to_owned(),
            year: Some(1999),
            medium: Medium::Film,
            holds: Holds::default(),
            reference: Some(REFERENCE),
            episode: None,
        },
        overview: None,
        minutes: Some(136),
        genres: Vec::new(),
        certificate: None,
        released: None,
        seasons: Vec::new(),
    }
}

/// Every service answering as a stack holding the film does, its file `size` bytes, and
/// the curator answering `deleted` of the file when asked to delete it.
fn holding(size: u64, deleted: Deletion) -> Arc<Fake> {
    serving(size, deleted, answered(&serde_json::json!(detail())))
}

/// The same, the media server answering `title` when asked which title a play was of.
fn serving(size: u64, deleted: Deletion, title: Answer) -> Arc<Fake> {
    answering_first(vec![(media::serve("title"), title)], size, deleted)
}

/// The same, each of `first` answering its route ahead of what the stack holding the film
/// answers.
fn answering_first(first: Vec<(&'static str, Answer)>, size: u64, deleted: Deletion) -> Arc<Fake> {
    let found = vec![FoundItem {
        id: CuratorId::integer(TITLE),
        title: "The Matrix".to_owned(),
        year: Some(1999),
        monitored: true,
        has_file: Some(true),
        reference: Some(REFERENCE),
    }];
    let files = vec![CuratedFile {
        id: CuratorId::integer(FILE),
        episodes: Vec::new(),
        path: "/data/media/movies/The Matrix (1999)/The Matrix.mkv".to_owned(),
        size,
    }];
    let gone = vec![DeletedFile {
        id: CuratorId::integer(FILE),
        came_to: deleted,
    }];
    let mut routes = first;
    routes.extend([
        ready(),
        (
            media::serve("title"),
            answered(&serde_json::json!(detail())),
        ),
        curators::answering(curators::FILM, "library", &found),
        curators::answering(curators::FILM, "files", &files),
        curators::answering(curators::FILM, "delete_files", &gone),
        curators::answering(curators::TELEVISION, "library", &Vec::<FoundItem>::new()),
        requests::answering("requests", &Vec::<serde_json::Value>::new()),
    ]);
    Fake::by_path(routes)
}

/// Record `value` for the setting `name` on `ctx`'s machine.
fn setting(ctx: &Ctx, name: &str, value: &str) {
    let settings = ctx.settings.env_file.as_deref().map_or_else(
        || unreachable!(),
        |env| env.with_file_name(crate::config::paths::SETTINGS),
    );
    let recorded = [(name, Some(value))].into();
    assert!(crate::settings::store::recorded(&settings, &recorded).is_ok());
}

/// What `action` answers: the report, or the code it was refused with.
async fn asked(ctx: &Ctx, action: CleanupAction) -> Result<CleanupReport, Code> {
    match cleaned(ctx, action).await {
        Ok(Outcome::Cleanup(report)) => Ok(*report),
        Ok(_) => unreachable!(),
        Err(problem) => Err(problem.code),
    }
}

/// The id of the plan `ctx` draws now.
async fn drawn(ctx: &Ctx) -> String {
    asked(ctx, CleanupAction::Plan)
        .await
        .ok()
        .and_then(|report| report.plan)
        .map(|plan| plan.id)
        .unwrap_or_default()
}

#[tokio::test]
async fn a_plan_drawn_is_applied_once_journalling_each_file_before_its_curator_deletes_it() {
    let http = holding(8_000_000_000, Deletion::AlreadyGone);
    let (_project, ctx) = stack("cleanup-applied", Arc::clone(&http), 200);

    let planned = asked(&ctx, CleanupAction::Plan).await;
    assert_eq!(
        planned.as_ref().map(|report| report.state),
        Ok(CleanupState::AwaitingConfirmation)
    );
    let id = planned
        .ok()
        .and_then(|report| report.plan)
        .map(|plan| plan.id);
    let id = id.unwrap_or_default();
    assert_eq!(
        asked(
            &ctx,
            CleanupAction::Apply {
                id: "never".to_owned()
            }
        )
        .await
        .err(),
        Some(NO_SUCH_PLAN)
    );

    let applied = asked(&ctx, CleanupAction::Apply { id: id.clone() }).await;
    let told = serde_json::to_string(&applied.as_ref().ok()).unwrap_or_default();
    assert!(!told.contains("ana"), "{told}");
    let files = applied
        .ok()
        .and_then(|report| report.applied)
        .map(|applied| applied.files)
        .unwrap_or_default();
    assert_eq!(
        files.iter().map(|file| file.came_to).collect::<Vec<_>>(),
        [Cleaned::AlreadyGone]
    );
    let asked_to_delete: Vec<Vec<i64>> =
        curators::told(&http.requests(), curators::FILM, "delete_files", "files");
    assert_eq!(asked_to_delete, [vec![FILE]]);
    let journal = journalled(&ctx);
    assert!(journal.contains(r#""action":"cleaned""#), "{journal}");
    assert!(!http.asked_for(curators::curating(curators::FILM, "remove")));

    assert_eq!(
        asked(&ctx, CleanupAction::Apply { id }).await.err(),
        Some(NO_SUCH_PLAN)
    );
}

#[tokio::test]
async fn a_plan_that_changed_before_it_was_applied_removes_nothing_and_answers_the_new_one() {
    let (_project, ctx) = stack(
        "cleanup-changed",
        holding(8_000_000_000, Deletion::Deleted),
        200,
    );
    let id = drawn(&ctx).await;
    let grown = holding(9_000_000_000, Deletion::Deleted);
    let ctx = ctx.with_http(Arc::clone(&grown) as Arc<dyn crate::ports::Http>);

    assert_eq!(
        asked(&ctx, CleanupAction::Apply { id: id.clone() })
            .await
            .err(),
        Some(PLAN_CHANGED)
    );
    assert!(!grown.asked_for(curators::curating(curators::FILM, "delete_files")));
    let shown = asked(&ctx, CleanupAction::Show).await.ok();
    let now = shown.and_then(|report| report.plan).map(|plan| plan.id);
    assert!(now.is_some_and(|now| now != id));
}

#[tokio::test]
async fn a_film_played_within_the_idle_days_is_no_candidate_and_nothing_matches() {
    let (_project, ctx) = stack(
        "cleanup-recent",
        holding(8_000_000_000, Deletion::Deleted),
        10,
    );
    let planned = asked(&ctx, CleanupAction::Plan).await;
    assert_eq!(
        planned.map(|report| (report.plan.is_none(), report.nothing_matches)),
        Ok((true, true))
    );
}

#[tokio::test]
async fn while_cleanup_is_held_a_plan_is_drawn_and_none_is_applied() {
    let http = holding(8_000_000_000, Deletion::Deleted);
    let (_project, ctx) = stack("cleanup-held", Arc::clone(&http), 200);
    setting(&ctx, crate::settings::own::CLEANUP, "held");

    let planned = asked(&ctx, CleanupAction::Plan).await;
    assert_eq!(
        planned.as_ref().map(|report| report.state),
        Ok(CleanupState::Held)
    );
    let id = planned
        .ok()
        .and_then(|report| report.plan)
        .map(|plan| plan.id);
    assert_eq!(
        asked(
            &ctx,
            CleanupAction::Apply {
                id: id.unwrap_or_default()
            }
        )
        .await
        .err(),
        Some(HELD)
    );
    assert!(!http.asked_for(curators::curating(curators::FILM, "delete_files")));
}

#[tokio::test]
async fn with_members_history_off_no_plan_is_drawn_and_the_proof_says_why() {
    let (_project, ctx) = stack(
        "cleanup-history-off",
        holding(8_000_000_000, Deletion::Deleted),
        200,
    );
    setting(&ctx, crate::settings::own::MEMBER_HISTORY, "off");

    assert_eq!(
        asked(&ctx, CleanupAction::Plan).await.err(),
        Some(NO_WATCH_DATA)
    );
    let proved = asked(&ctx, CleanupAction::Prove).await.ok();
    assert_eq!(
        proved.as_ref().map(|report| report.state),
        Some(CleanupState::Degraded)
    );
    assert!(proved
        .and_then(|report| report.proof.why)
        .is_some_and(|why| why.contains("members' history is off")));
}

/// Whether a plan is refused on `ctx`'s machine for plays that name no title, saying from
/// when one can be drawn.
async fn unnamed(ctx: &Ctx, from: &str) -> bool {
    let refused = cleaned(ctx, CleanupAction::Plan).await.err();
    refused.is_some_and(|problem| {
        let why = problem.detail.unwrap_or_default();
        problem.code == NO_WATCH_DATA && why.contains("name no title") && why.contains(from)
    })
}

/// While a play that names no title was heard within the idle days, what looks unwatched may
/// have been watched: history turned off for a while and on again, or deleted.
#[tokio::test]
async fn no_plan_is_drawn_while_a_play_that_names_no_title_is_within_the_idle_days() {
    let (_project, ctx) = stack(
        "cleanup-unnamed",
        holding(8_000_000_000, Deletion::Deleted),
        200,
    );
    assert!(!drawn(&ctx).await.is_empty());
    let days = crate::app::targets::layout(&ctx).map(|paths| paths.playback().join("days"));
    let days = days.unwrap_or_default();
    let idle = u64::from(crate::settings::cleanup_idle_days(&ctx));
    let midnight = ctx.stamp().seconds() / DAY * DAY;
    for (ago, refused) in [(5, true), (idle, true), (idle + 1, false)] {
        let on = midnight - ago * DAY;
        let day = crate::instant::Instant::from_seconds(on).day();
        let file = days.join(format!(
            "{}.json",
            day.map(|day| day.to_string()).unwrap_or_default()
        ));
        let counted = serde_json::json!({
            "plays": {}, "totals": { "plays": 1, "seconds": 60 }, "unnamed": on,
        });
        assert!(std::fs::write(&file, counted.to_string()).is_ok());
        let from = crate::instant::Instant::from_seconds(on + (idle + 1) * DAY).said();
        assert_eq!(unnamed(&ctx, &from).await, refused, "{ago} days ago");
        assert_eq!(drawn(&ctx).await.is_empty(), refused, "{ago} days ago");
        assert!(std::fs::remove_file(file).is_ok());
    }
}

/// The refusal says to remove the file of a day it could not read: what was heard on it stays
/// unknown, so no plan is drawn from the rest until it is past the idle days.
#[tokio::test]
async fn a_day_a_deletion_could_not_read_holds_cleanup_back_after_its_file_is_gone() {
    let (_project, ctx) = stack(
        "cleanup-unread-day",
        holding(8_000_000_000, Deletion::Deleted),
        200,
    );
    let days = crate::app::targets::layout(&ctx).map(|paths| paths.playback().join("days"));
    let on = ctx.stamp().seconds() / DAY * DAY - DAY;
    let day = crate::instant::Instant::from_seconds(on).day();
    let file = days.unwrap_or_default().join(format!(
        "{}.json",
        day.map(|day| day.to_string()).unwrap_or_default()
    ));
    assert!(std::fs::write(&file, "not a day").is_ok());
    let idle = u64::from(crate::settings::cleanup_idle_days(&ctx));
    let from = crate::instant::Instant::from_seconds(on + (idle + 2) * DAY).said();

    let forget = crate::app::PlaybackStatsAction::Forget { confirm: true };
    let refused = crate::automations::playback::answered(&ctx, forget)
        .await
        .err();
    assert!(
        refused
            .as_ref()
            .is_some_and(|problem| problem.code == HISTORY_LEFT && problem.meaning.contains(&from)),
        "{refused:?}"
    );

    assert!(std::fs::remove_file(file).is_ok());
    assert!(unnamed(&ctx, &from).await);
}

#[tokio::test]
async fn deleting_the_history_takes_the_plan_and_what_the_last_apply_removed_with_it() {
    let http = holding(8_000_000_000, Deletion::Deleted);
    let (_project, ctx) = stack("cleanup-forgotten", http, 200);
    let id = drawn(&ctx).await;
    assert!(asked(&ctx, CleanupAction::Apply { id }).await.is_ok());
    let id = drawn(&ctx).await;
    let kept = crate::app::targets::layout(&ctx).map(|paths| paths.cleanup().join("plans.json"));
    let kept = || std::fs::read_to_string(kept.clone().unwrap_or_default()).unwrap_or_default();
    assert!(kept().contains("The Matrix"));

    assert!(journalled(&ctx).contains("last_played"));

    for confirm in [false, true, true] {
        let held = journalled(&ctx).contains("last_played");
        assert_eq!(forgetting(&ctx, confirm).await, Ok(u64::from(held)));
    }

    assert!(!kept().contains("The Matrix"), "{}", kept());
    let journal = journalled(&ctx);
    assert!(!journal.contains("last_played") && !journal.contains("finished"));
    for said in ["The Matrix", r#""path":"#, r#""rule":"#, r#""plan":"#] {
        assert!(journal.contains(said), "{said}: {journal}");
    }
    let shown = asked(&ctx, CleanupAction::Show).await.ok();
    assert!(shown.is_some_and(|report| report.plan.is_none() && report.applied.is_none()));
    assert_eq!(
        asked(&ctx, CleanupAction::Apply { id }).await.err(),
        Some(NO_SUCH_PLAN)
    );
}

/// The change journal of `ctx`, as it is on disk.
fn journalled(ctx: &Ctx) -> String {
    crate::app::targets::layout(ctx)
        .and_then(|paths| std::fs::read_to_string(paths.journal()).ok())
        .unwrap_or_default()
}

/// Of how many titles deleting the history of `ctx` takes a last play out of the journal.
async fn forgetting(ctx: &Ctx, confirm: bool) -> Result<u64, Box<crate::error::Problem>> {
    let forget = crate::app::PlaybackStatsAction::Forget { confirm };
    let answered = crate::automations::playback::answered(ctx, forget).await?;
    let Outcome::PlaybackStats(report) = answered else {
        return Ok(u64::MAX);
    };
    Ok(report.forgetting.map_or(u64::MAX, |one| one.cleaned))
}

#[tokio::test]
async fn a_journal_that_cannot_be_rewritten_leaves_a_deletion_refused_with_the_plays_gone() {
    let http = holding(8_000_000_000, Deletion::Deleted);
    let (_project, ctx) = stack("cleanup-journal-shut", http, 200);
    let journal = crate::app::targets::layout(&ctx).map(|paths| paths.journal());
    let broken = "not a change\nnor this\n";
    assert!(std::fs::write(journal.unwrap_or_default(), broken).is_ok());

    let asked_only = forgetting(&ctx, false).await.err();
    assert!(asked_only.is_some_and(|problem| problem.code != HISTORY_LEFT));
    let refused = forgetting(&ctx, true).await.err();
    assert!(
        refused.as_ref().is_some_and(|problem| {
            problem.code == HISTORY_LEFT
                && problem.meaning.contains("Plays deleted for good: 1.")
                && problem.cause.is_some()
        }),
        "{refused:?}"
    );
    assert_eq!(journalled(&ctx), broken);

    let days = crate::app::targets::layout(&ctx).map(|paths| paths.playback().join("days"));
    let day = days.unwrap_or_default().join("2026-01-01.json");
    assert!(std::fs::write(day, "not a day").is_ok());
    let both = forgetting(&ctx, true).await.err();
    assert!(
        both.as_ref().is_some_and(|problem| {
            problem.summary.contains("2026-01-01")
                && problem
                    .cause
                    .as_ref()
                    .is_some_and(|cause| cause.summary.contains("change journal"))
        }),
        "{both:?}"
    );
}

/// The curators and the request service, answering as `inner` does, of which the first asked
/// `route` has the history of `ctx` deleted before it answers.
fn deleting_meanwhile(ctx: &Ctx, inner: Arc<Fake>, route: &'static str) -> Ctx {
    let deleting = ctx.clone().with_http(Fake::by_path(Vec::new()));
    ctx.clone().with_http(Fake::handing(move |request| {
        let (inner, deleting) = (Arc::clone(&inner), deleting.clone());
        Box::pin(async move {
            if request.url.ends_with(route) {
                let forget = crate::app::PlaybackStatsAction::Forget { confirm: true };
                let _ = crate::automations::playback::answered(&deleting, forget).await;
            }
            crate::ports::Http::send(inner.as_ref(), &request).await
        })
    }))
}

#[tokio::test]
async fn a_plan_is_not_kept_from_a_history_deleted_while_it_was_drawn_or_applied() {
    let route = requests::intake("requests");
    let http = || holding(8_000_000_000, Deletion::Deleted);
    let (_project, ctx) = stack("cleanup-deleted-meanwhile", http(), 200);
    let id = drawn(&ctx).await;
    let meanwhile = deleting_meanwhile(&ctx, http(), route);
    let applied = asked(&meanwhile, CleanupAction::Apply { id }).await;
    assert_eq!(applied.err(), Some(NO_SUCH_PLAN));

    played(&ctx, 200);
    let refused = cleaned(&meanwhile, CleanupAction::Plan).await;
    let why = refused.err().and_then(|problem| problem.detail);
    assert!(why.is_some_and(|why| why.contains("deleted while")));
    let shown = asked(&ctx, CleanupAction::Show).await.ok();
    assert!(shown.is_some_and(|report| report.plan.is_none()));
}

/// The history deleted while a curator deletes the plan's files: what the apply came to names
/// none of them afterwards, nor does the journal say when they were last played.
#[tokio::test]
async fn an_apply_the_history_is_deleted_during_keeps_no_title_of_what_it_removed() {
    let http = holding(8_000_000_000, Deletion::Deleted);
    let (_project, ctx) = stack("cleanup-deleted-in-apply", Arc::clone(&http), 200);
    let id = drawn(&ctx).await;
    let route = curators::curating(curators::FILM, "delete_files");
    let meanwhile = deleting_meanwhile(&ctx, http, route);

    let applied = asked(&meanwhile, CleanupAction::Apply { id }).await.ok();

    let applied = applied.and_then(|report| report.applied);
    assert!(applied.is_some_and(|applied| applied.files.is_empty()));
    let kept = crate::app::targets::layout(&ctx).map(|paths| paths.cleanup().join("plans.json"));
    let kept = std::fs::read_to_string(kept.unwrap_or_default()).unwrap_or_default();
    assert!(!kept.contains("The Matrix"), "{kept}");
    assert!(!journalled(&ctx).contains("last_played"));
}

#[tokio::test]
async fn a_setting_of_history_that_cannot_be_read_draws_no_plan_and_is_named() {
    let http = holding(8_000_000_000, Deletion::Deleted);
    let (_project, ctx) = stack("cleanup-history-unread", http, 200);
    setting(&ctx, crate::settings::own::MEMBER_HISTORY, "maybe");
    let refused = cleaned(&ctx, CleanupAction::Plan).await.err();
    let why = refused.and_then(|problem| problem.detail);
    assert!(why.is_some_and(|why| why.contains(crate::settings::own::MEMBER_HISTORY)));
}

#[tokio::test]
async fn a_rehearsed_apply_answers_the_plan_and_removes_nothing() {
    let http = holding(8_000_000_000, Deletion::Deleted);
    let (_project, ctx) = stack("cleanup-rehearsed", Arc::clone(&http), 200);
    let id = drawn(&ctx).await;
    let mut rehearsing = ctx.clone();
    rehearsing.dry_run = true;

    let rehearsed = asked(&rehearsing, CleanupAction::Apply { id: id.clone() }).await;
    assert_eq!(
        rehearsed.map(|report| (report.state, report.plan.map(|plan| plan.id))),
        Ok((CleanupState::DryRun, Some(id)))
    );
    assert!(!http.asked_for(curators::curating(curators::FILM, "delete_files")));
}

#[tokio::test]
async fn a_stack_recording_no_playback_answers_cleanup_unconfigured_and_refuses_a_plan() {
    let (_project, ctx) = machine("cleanup-unrun");
    assert_eq!(
        asked(&ctx, CleanupAction::Show)
            .await
            .map(|report| report.state),
        Ok(CleanupState::Unconfigured)
    );
    assert_eq!(
        asked(&ctx, CleanupAction::Plan).await.err(),
        Some(crate::error::codes::automation::NOT_RUN)
    );
}

#[tokio::test]
async fn a_media_server_that_does_not_answer_is_named_and_no_plan_is_drawn() {
    let (_project, ctx) = stack(
        "cleanup-unreached",
        serving(8_000_000_000, Deletion::Deleted, media::unavailable()),
        200,
    );
    assert_eq!(
        asked(&ctx, CleanupAction::Plan).await.err(),
        Some(NO_WATCH_DATA)
    );
    let proved = asked(&ctx, CleanupAction::Prove).await.ok();
    assert!(proved
        .and_then(|report| report.proof.why)
        .is_some_and(|why| why.contains("media server")));
}

#[tokio::test]
async fn a_plan_drawn_because_space_is_short_is_said_ready_once_and_applies_nothing() {
    let http = holding(8_000_000_000, Deletion::Deleted);
    let (_project, ctx) = stack("cleanup-pressed", Arc::clone(&http), 200);

    let told = told_ready(&ctx).await;
    assert!(told
        .as_ref()
        .is_some_and(|alert| alert.summary.contains("a cleanup plan is ready")));
    assert!(told_ready(&ctx).await.is_none());
    let shown = asked(&ctx, CleanupAction::Show).await;
    assert_eq!(
        shown.map(|report| (report.state, report.plan.map(|plan| plan.id))),
        Ok((
            CleanupState::AwaitingConfirmation,
            told.and_then(|alert| alert.id)
                .and_then(|id| id.split_once('#').map(|(_, plan)| plan.to_owned()))
        ))
    );
    assert!(crate::app::outbox::load(&ctx)
        .history()
        .iter()
        .any(|alert| alert.check == "cleanup.ready"));
    assert!(!http.asked_for(curators::curating(curators::FILM, "delete_files")));
}

#[tokio::test]
async fn space_running_short_with_nothing_to_clean_raises_nothing() {
    let (_project, ctx) = stack(
        "cleanup-pressed-nothing",
        holding(8_000_000_000, Deletion::Deleted),
        10,
    );
    assert!(told_ready(&ctx).await.is_none());
    assert!(!crate::app::outbox::load(&ctx)
        .history()
        .iter()
        .any(|alert| alert.check == "cleanup.ready"));
}

#[tokio::test]
async fn while_cleanup_is_held_space_running_short_draws_no_plan() {
    let (_project, ctx) = stack(
        "cleanup-pressed-held",
        holding(8_000_000_000, Deletion::Deleted),
        200,
    );
    setting(&ctx, crate::settings::own::CLEANUP, "held");
    assert!(told_ready(&ctx).await.is_none());
    assert_eq!(
        asked(&ctx, CleanupAction::Show)
            .await
            .map(|report| report.plan.is_none()),
        Ok(true)
    );
}
