//! The outside watcher held to what is in the stack here: what is taken from it as the forms
//! change, what never is, and what is said before and after.

use super::super::super::watching::unwatching;
use super::*;
use crate::app::engine::halted;
use crate::ports::docker::{Health, Lifecycle};
use crate::stack::compose::Action;
use lemonfiber_fixtures::support::{Question, Reporting};

/// A service only the forms that search and download hold.
const SEARCHING: &str = "sonarr";

/// A service of the library's own, which the household is handed.
const LIBRARY: &str = "door";

/// The tag of the monitor of the household's way in to `service`.
fn entry(service: &str) -> String {
    Covers::EntryPoint(service.to_owned()).tag()
}

/// The tag of `service`'s monitor.
fn tag(service: &str) -> String {
    Covers::Service(service.to_owned()).tag()
}

/// A monitor under each of `tags`, as the watcher holds it.
fn monitored(tags: &[String]) -> String {
    let monitors: Vec<serde_json::Value> = tags
        .iter()
        .map(|tag| {
            serde_json::json!({
                "id": tag, "tag": tag, "name": "made", "kind": "http", "target": "x",
                "active": true, "heartbeat": null, "state": "up", "since": 1,
                "last_reading": 1,
            })
        })
        .collect();
    serde_json::Value::from(monitors).to_string()
}

/// A machine holding a monitor of the library's service and of the searching one, whose
/// `forms` were last started and came up whole.
fn machine(project: &std::path::Path, forms: &[&str]) -> (Ctx, Arc<Fake>) {
    let http = holding(&monitored(&[entry(LIBRARY), tag(SEARCHING)]));
    let ctx = watching(project, http.clone());
    crate::test_support::started_whole(&ctx, forms);
    (ctx, http)
}

/// Everything the step says over [`beside`].
async fn all(ctx: &Ctx, project: &std::path::Path) -> Vec<Wiring> {
    let fillers = beside(project);
    seed_watcher(ctx, &carried_over(fillers.clone()), &fillers).await
}

/// Each wiring of `wirings` resting in `state`, by name.
fn resting(wirings: &[Wiring], state: &State) -> Vec<String> {
    wirings
        .iter()
        .filter(|wiring| &wiring.state == state)
        .map(|wiring| wiring.connection.clone())
        .collect()
}

/// Why the step kept back every monitor it would take away, where it did.
fn kept_back(wirings: &[Wiring]) -> Option<&str> {
    wirings.iter().find_map(|wiring| match &wiring.state {
        State::Skipped { reason } => Some(reason.as_str()),
        _ => None,
    })
}

#[tokio::test]
async fn the_monitors_follow_the_forms_there_and_back() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-following");
    for (forms, searching) in [(["library"], false), (["auto"], true), (["library"], false)] {
        let (ctx, http) = machine(&project, &forms);

        let wirings = all(&ctx, &project).await;

        let told = provisioned(&http);
        assert_eq!(
            told.contains(&tag(SEARCHING)),
            searching,
            "{forms:?}: {told:?}"
        );
        let went = retired(&http);
        assert_eq!(went.contains(&tag(SEARCHING)), !searching, "{went:?}");
        assert_eq!(
            resting(&wirings, &State::TakenBack)
                == [
                    "The outside watcher's monitor of sonarr, with its history, which cannot be \
                     brought back"
                ],
            !searching,
            "{wirings:?}"
        );
    }
}

#[tokio::test]
async fn a_start_nobody_asked_for_takes_nothing_away() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-by-itself");
    let (ctx, http) = machine(&project, &["library"]);

    let wirings = all(&ctx.by_itself(), &project).await;

    assert!(retired(&http).is_empty());
    assert!(provisioned(&http).contains(&entry(LIBRARY)));
    assert!(kept_back(&wirings).is_some_and(|why| why.contains("the machine came back")));
}

#[tokio::test]
async fn forms_that_did_not_come_up_whole_take_nothing_away() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-halfway");
    let (ctx, http) = machine(&project, &["auto"]);
    let mut record = Kept::default();
    record.made.insert(tag(SEARCHING), kept_as(&tag(SEARCHING)));
    kept::keep(&ctx, &record);
    let mut returning = crate::autostart::run::load(&ctx);
    returning.started(&["library".to_owned()]);
    crate::autostart::run::save(&ctx, &returning);
    let unnamed = all(&ctx, &project).await;
    assert!(kept_back(&unnamed).is_some_and(|why| !why.contains("did not come up")));
    crate::autostart::run::fell_short(&ctx, &["seerr".to_owned()]);

    let wirings = all(&ctx, &project).await;

    assert!(retired(&http).is_empty());
    assert!(
        kept_back(&wirings).is_some_and(|why| why.contains("have not come up whole")
            && why.contains("seerr did not come up")
            && why.contains("next start or switch"))
    );
    assert_eq!(
        kept::held(&ctx).made.get(&tag(SEARCHING)),
        Some(&kept_as(&tag(SEARCHING)))
    );
}

#[tokio::test]
async fn a_service_of_its_form_with_no_container_for_a_moment_keeps_its_monitor() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-replaced");
    let (ctx, http) = machine(&project, &["library"]);
    let running = ctx.seams.engine.list(&ctx.settings.project).await;
    let running = running.unwrap_or_default();
    assert!(!running.iter().any(|one| one.service == LIBRARY));

    let _ = all(&ctx, &project).await;

    assert!(!retired(&http).contains(&entry(LIBRARY)));
    assert!(provisioned(&http).contains(&entry(LIBRARY)));
}

#[tokio::test]
async fn an_engine_listing_nothing_takes_nothing_away_and_is_said() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-unlisted");
    let (mut ctx, http) = machine(&project, &["library"]);
    let mut record = Kept::default();
    record.made.insert(tag(SEARCHING), kept_as(&tag(SEARCHING)));
    kept::keep(&ctx, &record);
    ctx.seams.engine =
        Arc::new(crate::test_support::contracted_engine(&[WATCHER]).refusing(&[Question::List]));

    let wirings = all(&ctx, &project).await;

    assert!(retired(&http).is_empty());
    assert!(
        kept_back(&wirings).is_some_and(|why| why.contains("Docker could not say")),
        "{wirings:?}"
    );
    assert_eq!(kept::held(&ctx), record);
}

#[tokio::test]
async fn a_service_stopped_alone_keeps_its_monitor() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-alone");
    let (mut ctx, http) = machine(&project, &["library"]);
    let stopped = Reporting::holding(&[LIBRARY], Lifecycle::Exited, Health::None).exiting(0);
    ctx.seams.engine =
        Arc::new(crate::test_support::contracted_engine(&[WATCHER]).alongside(stopped));
    let named = [LIBRARY.to_owned()];
    halted::after(&ctx, &Action::Stop(named.to_vec()), &named, Vec::new()).await;

    let _ = all(&ctx, &project).await;

    assert!(!retired(&http).contains(&entry(LIBRARY)));
    assert!(provisioned(&http).contains(&entry(LIBRARY)));
}

#[tokio::test]
async fn a_rehearsed_pass_names_what_it_would_take_away() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-would");
    let (ctx, http) = machine(&project, &["library"]);

    let wirings = all(&ctx.rehearsing(), &project).await;

    assert!(retired(&http).is_empty());
    let would = resting(&wirings, &State::WouldTakeBack);
    assert!(
        matches!(would.as_slice(), [one] if one.contains("monitor of sonarr, with its history")),
        "{would:?}"
    );
}

#[tokio::test]
async fn what_a_start_would_take_away_is_said_before_it() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-before");
    let http = holding(&monitored(&[entry(LIBRARY), tag(SEARCHING)]));
    let ctx = installed(&project, http.clone());
    let named = |form: &str| vec![form.to_owned()];

    let library = unwatching(&ctx, &named("library"), &[]).await;
    let auto = unwatching(&ctx, &named("auto"), &[]).await;

    assert!(
        library.as_ref().is_some_and(|said| said.contains("sonarr")
            && !said.contains(LIBRARY)
            && said.contains("history, which cannot be brought back")),
        "{library:?}"
    );
    assert!(
        !auto.unwrap_or_default().contains("sonarr"),
        "auto holds sonarr"
    );
    assert!(retired(&http).is_empty());
}

#[tokio::test]
async fn what_a_start_took_away_is_said_after_it() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-after");
    let http = holding(&monitored(&[entry(LIBRARY), tag(SEARCHING)]));
    let ctx = installed(&project, http.clone());
    crate::test_support::started_whole(&ctx, &["library"]);

    let said = remonitored(&ctx).await;

    assert!(
        said.as_ref()
            .is_some_and(|said| said.contains("Taken away from it")
                && said.contains("sonarr")
                && said.contains("cannot be brought back")),
        "{said:?}"
    );
    assert!(retired(&http).contains(&tag(SEARCHING)));
}

#[tokio::test]
async fn what_a_start_kept_back_is_said_after_it() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-kept-back");
    let http = holding(&monitored(&[tag(SEARCHING)]));
    let ctx = installed(&project, http.clone());
    crate::test_support::started_whole(&ctx, &["library"]);

    let said = remonitored(&ctx.by_itself()).await;

    assert!(
        said.as_ref()
            .is_some_and(|said| said.contains("not in the stack here: none was taken away")),
        "{said:?}"
    );
    assert!(retired(&http).is_empty());
}

#[tokio::test]
async fn a_start_whose_engine_lists_nothing_is_said_to_take_nothing_away() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-before-unlisted");
    let mut ctx = installed(&project, holding("[]"));
    let mut record = Kept::default();
    record.made.insert(tag(SEARCHING), kept_as(&tag(SEARCHING)));
    kept::keep(&ctx, &record);
    ctx.seams.engine =
        Arc::new(crate::test_support::contracted_engine(&[WATCHER]).refusing(&[Question::List]));

    let said = unwatching(&ctx, &["library".to_owned()], &[]).await;

    assert!(
        said.as_ref()
            .is_some_and(|said| said.contains("Docker could not say")),
        "{said:?}"
    );
}

#[tokio::test]
async fn a_stack_that_cannot_be_read_changes_no_monitor_and_is_said() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-stackless");
    let (mut ctx, http) = machine(&project, &["library"]);
    ctx.stack = crate::test_support::nowhere();

    let wirings = all(&ctx, &project).await;

    assert!(kept_back(&wirings).is_some_and(|why| !why.is_empty()));
    assert!(provisioned(&http).is_empty() && retired(&http).is_empty());
}

#[tokio::test]
async fn a_start_that_takes_nothing_away_says_nothing_of_the_watcher() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-before-same");
    let ctx = installed(&project, holding(&monitored(&[entry(LIBRARY)])));

    assert_eq!(unwatching(&ctx, &["library".to_owned()], &[]).await, None);
}

#[tokio::test]
async fn a_monitor_the_watcher_will_not_remove_is_not_said_to_be_taken_away() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-not-removed");
    let http = Fake::by_path(vec![
        (MONITORS, Answer::reply(200, monitored(&[tag(SEARCHING)]))),
        (PROVISION_ALL, one_a_call()),
        (PROVISION, Answer::reply(200, PROVISIONED)),
        (RETIRE, Answer::reply(503, "")),
    ]);
    let ctx = watching(&project, http);
    crate::test_support::started_whole(&ctx, &["library"]);

    let wirings = all(&ctx, &project).await;

    assert!(resting(&wirings, &State::TakenBack).is_empty());
    assert!(
        wirings.iter().any(
            |wiring| matches!(&wiring.state, State::Failed { detail } if detail.contains("sonarr"))
        ),
        "{wirings:?}"
    );
}
