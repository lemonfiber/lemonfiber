//! What an undo of an update takes from the outside watcher: said by its rehearsal, and in
//! what it came to.

use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Reporting;

use super::super::stack_of;
use super::undoing::{last, moved};
use crate::app::Ctx;
use crate::app::plugins::tests::undo;
use crate::app::watcher::fixtures::PLUGIN;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::service::Covers;
use crate::test_support::{CONTRACTED_KEY, contracted, contracted_engine};

/// The service the household reads on that only the newer version brings.
const SHELF: &str = "shelf";

/// A machine updated to a version that brings [`SHELF`] too, whose outside watcher, installed
/// beside it, holds the monitor of the household's way in there; with what it is asked over.
async fn covered(name: &str) -> (Ctx, Arc<Fake>) {
    let mut ctx = moved(name).await;
    let mut register = crate::app::plugins::read_or_empty(&ctx);
    let mut now = register.holds("komga").cloned();
    register.forget("komga");
    if let Some(now) = &mut now {
        let brought = crate::door::fixtures::serving(SHELF, &["comics"]);
        now.services.extend(brought.services);
    }
    assert!(now.is_some_and(|now| register.record(now).is_ok()));
    let watcher = contracted(PLUGIN, PLUGIN, "status.watch");
    assert!(register.record(watcher).is_ok());
    let kept = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    let key = crate::plugin::key_file(&stack_of(&ctx), PLUGIN);
    assert!(crate::config::store::write(&key, CONTRACTED_KEY).is_ok());
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let fills = (crate::wiring::FILLS_KEY, "status.watch=watcher");
    assert!(crate::config::store::set(&env, fills.0, fills.1).is_ok());
    crate::test_support::started_whole(&ctx, &[]);
    let beside = Reporting::holding(&["komga", SHELF], Lifecycle::Running, Health::Healthy);
    ctx.seams.engine = Arc::new(contracted_engine(&[PLUGIN]).alongside(beside));
    let held = serde_json::json!([{
        "id": "3", "tag": Covers::EntryPoint(SHELF.to_owned()).tag(), "name": "made",
        "kind": "http", "target": "x", "active": true, "heartbeat": null, "state": "up",
        "since": 1, "last_reading": 1,
    }]);
    let http = Fake::by_path(vec![
        ("/api/v1/libraries", Answer::reply(200, "[]")),
        (
            "/lemonfiber/status.watch/v1/monitors",
            Answer::reply(200, held.to_string()),
        ),
        (
            "/lemonfiber/status.watch/v1/provision_all",
            Answer::served(
                500,
                crate::ports::http::PROBLEM,
                r#"{"type":"unsupported","detail":"it takes one monitor a call"}"#,
            ),
        ),
        (
            "/lemonfiber/status.watch/v1/provision",
            Answer::reply(200, r#"{"id":"7","instead":null}"#),
        ),
        ("/lemonfiber/status.watch/v1/retire", Answer::reply(204, "")),
    ]);
    (ctx.with_http(http.clone()), http)
}

/// How often the watcher was told to give a monitor up.
fn retired(http: &Fake) -> usize {
    let sent = http.requests();
    sent.iter()
        .filter(|one| one.url.ends_with("/retire"))
        .count()
}

/// The monitor of a service only the newer version brings goes with it, its history too. The
/// rehearsal says so and takes nothing, and the undo says so once it did.
#[tokio::test(start_paused = true)]
async fn an_undo_names_the_monitor_that_goes_with_the_newer_version() {
    let (ctx, http) = covered("undone-watched").await;

    let would = undo(&ctx.clone().rehearsing(), last(&ctx)).await;

    let said = would.ok().and_then(|one| one.watched).unwrap_or_default();
    assert!(
        said.contains("would lose") && said.contains("the household's way in to shelf"),
        "{said}"
    );
    assert_eq!(retired(&http), 0);

    let undone = undo(&ctx, last(&ctx)).await;

    assert!(undone.is_ok(), "{:?}", undone.err());
    let said = undone.ok().and_then(|one| one.watched).unwrap_or_default();
    assert!(said.contains("the household's way in to shelf"), "{said}");
    assert_eq!(retired(&http), 1);
}
