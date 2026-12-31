//! The outside watcher, held over `status.watch` to a monitor for every critical service,
//! household entry point and hosted job, each under lemonfiber's own tag.

use super::super::watching::{remonitor, remonitored, seed_watcher, sentence};
use super::*;
use crate::app::watcher::kept::{self, Kept, Made};
use crate::ports::hosting::{Manager, Standing};
use crate::ports::service::{Covers, MonitorKind, Provision};
use lemonfiber_contract::Refusal;
use lemonfiber_fixtures::hosting::Hosting;

mod at_once;
mod in_the_stack;
mod losing;

/// The plugin a contract-speaking watcher is installed as.
const WATCHER: &str = "watcher";

/// [`WATCHER`] as first-party.
const WATCHER_TRUSTED: [crate::plugin::first_party::FirstParty; 1] =
    crate::test_support::first_party(WATCHER);

/// Where the watcher is asked every monitor it holds.
const MONITORS: &str = "/lemonfiber/status.watch/v1/monitors";

/// Where the watcher is told to make or update a monitor.
const PROVISION: &str = "/lemonfiber/status.watch/v1/provision";

/// Where the watcher is told to remove a monitor.
const RETIRE: &str = "/lemonfiber/status.watch/v1/retire";

/// Where the watcher is told every monitor at once.
const PROVISION_ALL: &str = "/lemonfiber/status.watch/v1/provision_all";

/// The adapter's answer refusing the call it was asked with `refusal`.
fn refusing(refusal: &Refusal) -> Answer {
    let body = serde_json::to_string(refusal).unwrap_or_default();
    Answer::served(refusal.kind.status(), crate::ports::http::PROBLEM, body)
}

/// A watcher that takes one monitor a call, told them all at once.
fn one_a_call() -> Answer {
    refusing(&Refusal::not_known("provision_all"))
}

/// What the watcher answers every provision with.
const PROVISIONED: &str = r#"{"id":"7","instead":null}"#;

/// The stack this build carries.
fn carried() -> Vec<lemonfiber_manifest::Service> {
    crate::test_support::stack()
        .manifest()
        .map(|manifest| manifest.services)
        .unwrap_or_default()
}

/// The watcher's plugin beside the carried stack.
fn beside(project: &std::path::Path) -> crate::wiring::Fillers {
    let plugin = crate::test_support::contracted(WATCHER, WATCHER, "status.watch");
    fillers_trusting(carried(), &[plugin], project, &WATCHER_TRUSTED)
}

/// A context reaching the watcher over `http`, on a machine whose service manager hosts
/// the guard and nothing else.
fn watching(project: &std::path::Path, http: Arc<Fake>) -> Ctx {
    let manager = Hosting::holding(
        Manager::Launchd,
        "watch",
        Hosting::installed("watch", Standing::Running),
    );
    let mut ctx = contracted_ctx(project, WATCHER, true, http)
        .with_hosting(manager as Arc<dyn crate::ports::Host>);
    ctx.settings.stack_dir = Some(project.to_path_buf());
    crate::test_support::started_whole(&ctx, &[]);
    ctx
}

/// The carried stack watched as `fillers` settle it, nothing installed.
fn carried_over(fillers: crate::wiring::Fillers) -> crate::seed::run::Watched {
    crate::seed::run::Watched {
        services: carried(),
        installed: Vec::new(),
        addressed: fillers,
    }
}

/// What the step settled in over [`beside`], where it ran.
async fn seeded(ctx: &Ctx, project: &std::path::Path) -> Option<State> {
    let fillers = beside(project);
    seed_watcher(ctx, &carried_over(fillers.clone()), &fillers)
        .await
        .into_iter()
        .next()
        .map(|wiring| wiring.state)
}

/// Every provision the watcher was told, in order.
fn provisions(http: &Fake) -> Vec<serde_json::Value> {
    http.requests()
        .iter()
        .filter(|one| one.url.ends_with(PROVISION))
        .filter_map(|one| one.body.as_deref())
        .filter_map(|body| serde_json::from_str::<serde_json::Value>(body).ok())
        .filter_map(|body| body.get("provision").cloned())
        .collect()
}

/// The tag of every provision the watcher was told, in order.
fn provisioned(http: &Fake) -> Vec<String> {
    provisions(http)
        .iter()
        .filter_map(|provision| provision.get("tag").and_then(serde_json::Value::as_str))
        .map(str::to_owned)
        .collect()
}

/// What the watcher was told to provision under `tag`.
fn provision_of(http: &Fake, tag: &str) -> Option<serde_json::Value> {
    provisions(http)
        .into_iter()
        .find(|provision| provision.get("tag").and_then(serde_json::Value::as_str) == Some(tag))
}

/// The tag of every monitor the watcher was told to remove.
fn retired(http: &Fake) -> Vec<String> {
    http.requests()
        .iter()
        .filter(|one| one.url.ends_with(RETIRE))
        .filter_map(|one| one.body.as_deref())
        .filter_map(|body| serde_json::from_str::<serde_json::Value>(body).ok())
        .filter_map(|body| {
            body.get("tag")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
        .collect()
}

/// A watcher holding `monitors`, taking every provision and retirement.
fn holding(monitors: &str) -> Arc<Fake> {
    Fake::by_path(vec![
        (MONITORS, Answer::reply(200, monitors.to_owned())),
        (PROVISION_ALL, one_a_call()),
        (PROVISION, Answer::reply(200, PROVISIONED)),
        (RETIRE, Answer::reply(204, "")),
    ])
}

/// A record holding one monitor under `tag`, by the id the watcher answers.
fn kept_as(tag: &str) -> Made {
    Made {
        id: "7".to_owned(),
        asked: Provision {
            tag: tag.to_owned(),
            kind: MonitorKind::Http,
            target: "http://gone:1".to_owned(),
            every_s: 60,
            grace_s: None,
            retries: 3,
            accepted: None,
        },
        path: None,
        unconfigured: None,
    }
}

#[tokio::test]
async fn every_critical_service_entry_point_and_hosted_job_is_given_a_monitor_under_its_tag() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-provisioned");
    let http = holding("[]");
    let mut ctx = watching(&project, http.clone());
    ctx.settings.protocols = crate::config::Protocols::both();

    assert_eq!(seeded(&ctx, &project).await, Some(State::Wired));

    let tags = provisioned(&http);
    let critical: Vec<String> = carried()
        .iter()
        .filter(|service| {
            matches!(
                service.criticality,
                lemonfiber_manifest::Criticality::Critical | lemonfiber_manifest::Criticality::Core
            )
        })
        .map(|service| Covers::Service(service.id.clone()).tag())
        .collect();
    assert!(!critical.is_empty());
    for tag in &critical {
        assert!(tags.contains(tag), "{tag} in {tags:?}");
    }
    assert!(
        tags.iter().any(|tag| tag.starts_with("lemonfiber:entry:")),
        "{tags:?}"
    );
    assert!(
        tags.contains(&Covers::Job("guard".to_owned()).tag()),
        "{tags:?}"
    );
    assert!(
        !tags.contains(&Covers::Job("expiring".to_owned()).tag()),
        "{tags:?}"
    );
    assert!(
        tags.iter().all(|tag| Covers::read(tag).is_some()),
        "{tags:?}"
    );
    let record = kept::held(&ctx);
    assert_eq!(record.made.len(), tags.len());
    assert!(record.made.values().all(|made| made.id == "7"));
    assert!(retired(&http).is_empty());
}

#[tokio::test]
async fn a_watcher_already_holding_every_monitor_as_provisioned_is_left_as_it_is() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-held");
    let first = holding("[]");
    let ctx = watching(&project, first);
    assert_eq!(seeded(&ctx, &project).await, Some(State::Wired));

    let held = serde_json::json!([{
        "id": "7", "tag": null, "name": "made", "kind": "http", "target": "x",
        "active": true, "heartbeat": null, "state": "up", "since": 1, "last_reading": 1,
    }])
    .to_string();
    let again = holding(&held);
    let ctx = watching(&project, again.clone());
    assert_eq!(seeded(&ctx, &project).await, Some(State::AlreadyWired));

    let mut rehearsing = watching(&project, holding(&held));
    rehearsing.dry_run = true;
    assert_eq!(
        seeded(&rehearsing, &project).await,
        Some(State::AlreadyWired)
    );
}

#[tokio::test]
async fn a_rehearsal_says_how_many_it_would_hold_and_provisions_and_retires_nothing() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-rehearsed");
    let http = holding(
        r#"[{"id":"3","tag":"lemonfiber:job:old","name":"old","kind":"heartbeat","target":"old","active":true,"heartbeat":null,"state":"up","since":1,"last_reading":null}]"#,
    );
    let mut ctx = watching(&project, http.clone());
    ctx.dry_run = true;

    let state = seeded(&ctx, &project).await;

    assert!(
        matches!(&state, Some(State::WouldWire { yours: Some(yours), ours: Some(ours) })
            if yours == "0 monitors" && ours.ends_with("monitors")),
        "{state:?}"
    );
    assert!(provisioned(&http).is_empty());
    assert!(retired(&http).is_empty());
    let mut record = Kept::default();
    let gone = Covers::Service("gone".to_owned()).tag();
    record.made.insert(gone.clone(), kept_as(&gone));
    kept::keep(&ctx, &record);
    assert_eq!(kept::held(&ctx), Kept::default());
}

#[tokio::test]
async fn what_the_watcher_watches_instead_is_kept_beside_what_it_was_asked_to_watch() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-instead");
    let http = Fake::by_path(vec![
        (MONITORS, Answer::reply(200, "[]")),
        (PROVISION_ALL, one_a_call()),
        (
            PROVISION,
            Answer::reply(
                200,
                r#"{"id":"7","instead":{"watches":"the status alone","why":"it reads no body"}}"#,
            ),
        ),
    ]);
    let ctx = watching(&project, http);

    assert_eq!(seeded(&ctx, &project).await, Some(State::Wired));

    let record = kept::held(&ctx);
    let sonarr = record.made.get(&Covers::Service("sonarr".to_owned()).tag());
    assert!(
        sonarr.is_some_and(|made| made
            .unconfigured
            .as_ref()
            .is_some_and(|said| said.wanted == made.asked.target
                && said.watches == "the status alone"
                && said.why == "it reads no body")),
        "{sonarr:?}"
    );
    let entry = record.made.iter().find(|(tag, made)| {
        tag.starts_with("lemonfiber:entry:") && made.path == Some(crate::model::WatchPath::Internal)
    });
    assert!(
        entry.is_some_and(|(_, made)| made
            .unconfigured
            .as_ref()
            .is_some_and(|said| said.wanted == "the address the household is handed"
                && said.watches == "the status alone")),
        "{entry:?}"
    );
}

#[test]
fn a_pass_is_said_where_it_provisioned_or_could_not_and_not_where_it_held_already() {
    for state in [
        State::Failed {
            detail: "refused".to_owned(),
        },
        State::Skipped {
            reason: "refused".to_owned(),
        },
        State::Unmatched {
            reason: "refused".to_owned(),
        },
    ] {
        assert!(
            sentence(&state).is_some_and(|said| said.ends_with(": refused")),
            "{state:?}"
        );
    }
    assert!(sentence(&State::Wired).is_some());
    assert_eq!(sentence(&State::AlreadyWired), None);
}

#[tokio::test]
async fn a_tagged_monitor_covering_what_is_gone_is_retired_and_the_operators_are_not() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-retired");
    let monitors = serde_json::json!([
        { "id": "3", "tag": "lemonfiber:job:old", "name": "old", "kind": "heartbeat",
          "target": "old", "active": true, "heartbeat": null, "state": "up", "since": 1,
          "last_reading": null },
        { "id": "4", "tag": null, "name": "router", "kind": "ping", "target": "10.0.0.1",
          "active": true, "heartbeat": null, "state": "up", "since": 1, "last_reading": 1 },
        { "id": "5", "tag": "kuma:mine", "name": "mine", "kind": "dns", "target": "a",
          "active": true, "heartbeat": null, "state": "up", "since": 1, "last_reading": 1 },
    ])
    .to_string();
    let http = holding(&monitors);
    let ctx = watching(&project, http.clone());
    let gone = Covers::Service("gone".to_owned()).tag();
    let mut record = Kept::default();
    record.made.insert(gone.clone(), kept_as(&gone));
    kept::keep(&ctx, &record);

    assert_eq!(seeded(&ctx, &project).await, Some(State::Wired));

    assert_eq!(
        retired(&http),
        ["lemonfiber:job:old".to_owned(), gone.clone()]
    );
    assert!(!kept::held(&ctx).made.contains_key(&gone));
}

#[tokio::test]
async fn a_watcher_that_will_not_provision_or_retire_keeps_what_the_record_held() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-refusing");
    let http = Fake::by_path(vec![
        (MONITORS, Answer::reply(200, "[]")),
        (PROVISION_ALL, one_a_call()),
        (PROVISION, Answer::reply(503, "")),
        (RETIRE, Answer::reply(503, "")),
    ]);
    let ctx = watching(&project, http.clone());
    let guard = Covers::Job("guard".to_owned()).tag();
    let gone = Covers::Service("gone".to_owned()).tag();
    let mut record = Kept::default();
    record.made.insert(guard.clone(), kept_as(&guard));
    record.made.insert(gone.clone(), kept_as(&gone));
    kept::keep(&ctx, &record);

    let state = seeded(&ctx, &project).await;

    assert!(matches!(state, Some(State::Failed { .. })), "{state:?}");
    assert_eq!(kept::held(&ctx), record);

    let elsewhere = lemonfiber_fixtures::scratch::Scratch::new("watcher-refusing-to-retire");
    let retiring = watching(
        &elsewhere,
        Fake::by_path(vec![
            (MONITORS, Answer::reply(200, "[]")),
            (PROVISION_ALL, one_a_call()),
            (PROVISION, Answer::reply(200, PROVISIONED)),
            (RETIRE, Answer::reply(503, "")),
        ]),
    );
    kept::keep(&retiring, &record);
    let state = seeded(&retiring, &elsewhere).await;
    assert!(matches!(state, Some(State::Failed { .. })), "{state:?}");
    assert!(kept::held(&retiring).made.contains_key(&gone));
}

#[tokio::test]
async fn a_watcher_that_cannot_say_what_it_holds_is_told_nothing() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-unreached");
    let http = Fake::by_path(vec![(MONITORS, Answer::reply(503, ""))]);
    let ctx = watching(&project, http.clone());

    let state = seeded(&ctx, &project).await;

    assert!(matches!(state, Some(State::Failed { .. })), "{state:?}");
    assert!(provisioned(&http).is_empty());
}

#[tokio::test]
async fn a_stack_nothing_watches_is_not_asked() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-absent");
    let http = Fake::by_path(Vec::new());
    let ctx = watching(&project, http.clone());

    let fillers = fillers_at(carried(), &project);
    assert!(seed_watcher(&ctx, &carried_over(fillers.clone()), &fillers)
        .await
        .is_empty());
    assert!(http.requests().is_empty());
}

/// A context with the watcher installed and filling `status.watch`, reached over `http`.
fn installed(project: &std::path::Path, http: Arc<Fake>) -> Ctx {
    crate::app::watcher::fixtures::installed(project, true, http)
}

#[tokio::test]
async fn the_watcher_is_provisioned_again_over_the_stack_and_what_is_installed() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-remonitored");
    let ctx = installed(&project, holding("[]"));
    assert!(remonitored(&ctx)
        .await
        .is_some_and(|said| said.starts_with("The outside watcher holds")));

    let held = serde_json::json!([{
        "id": "7", "tag": null, "name": "made", "kind": "http", "target": "x",
        "active": true, "heartbeat": null, "state": "up", "since": 1, "last_reading": 1,
    }])
    .to_string();
    let holding_every_one = holding(&held);
    assert_eq!(
        remonitored(&installed(&project, holding_every_one.clone())).await,
        None
    );
    assert!(!provisioned(&holding_every_one).is_empty());

    let refusing = installed(
        &project,
        Fake::by_path(vec![(MONITORS, Answer::reply(503, ""))]),
    );
    assert!(remonitored(&refusing)
        .await
        .is_some_and(|said| said.starts_with("The outside watcher's monitors could not")));

    let mut stackless = ctx;
    stackless.stack = crate::test_support::nowhere();
    assert_eq!(remonitor(&stackless).await, None);
}

/// The egress guard of the carried stack, waiting for its tunnel until the operator gives it.
const WAITING: &str = "gluetun";

#[tokio::test]
async fn a_service_waiting_for_its_setup_is_watched_while_it_fills_nothing() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-waiting");
    let http = holding("[]");
    let mut ctx = installed(&project, http.clone());
    ctx.settings.protocols = crate::config::Protocols::both();
    let names = |services: &[lemonfiber_manifest::Service]| {
        services.iter().any(|service| service.id == WAITING)
    };
    assert!(
        crate::seed::run::read_watched(&ctx).is_ok_and(|(watched, fillers)| names(
            &watched.services
        ) && watched
            .addressed
            .service(WAITING)
            .is_some()
            && fillers.service(WAITING).is_none()),
        "{WAITING} is watched at its address and fills nothing"
    );
    assert!(
        crate::seed::run::managed(&ctx).is_some_and(|(services, _, _)| !names(&services)),
        "{WAITING} is managed while it waits"
    );

    let came = remonitor(&ctx).await;
    assert!(matches!(came, Some((State::Wired, None))), "{came:?}");

    let tag = Covers::Service(WAITING.to_owned()).tag();
    let asked = provision_of(&http, &tag);
    assert_eq!(
        asked
            .as_ref()
            .and_then(|provision| provision.pointer("/kind"))
            .and_then(serde_json::Value::as_str),
        Some("port"),
        "{WAITING} is checked at its address, never as a container: {asked:?}"
    );
}
