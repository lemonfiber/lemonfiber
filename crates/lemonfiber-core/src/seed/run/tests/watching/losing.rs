//! What an act on a plugin or on a setting takes from the outside watcher, said before it and
//! named in what it came to.

use super::super::super::watching::losing;
use super::*;
use crate::app::plugins::{plugins, Asked, Consent};
use crate::app::{record, Settling};
use crate::plugin::Register;
use crate::ports::docker::{Health, Lifecycle};
use lemonfiber_fixtures::support::Reporting;

/// A plugin the household reads its comics on.
const SHELF: &str = "komga";

/// The tag of the household's way in to [`SHELF`].
fn way_in() -> String {
    Covers::EntryPoint(SHELF.to_owned()).tag()
}

/// [`SHELF`], as it is installed.
fn shelf() -> crate::plugin::Installed {
    let mut shelf = crate::door::fixtures::serving(SHELF, &["comics"]);
    SHELF.clone_into(&mut shelf.plugin);
    shelf
}

/// A machine whose watcher holds the monitor of [`SHELF`], installed and running beside it,
/// every form started whole.
fn machine(project: &std::path::Path) -> (Ctx, Arc<Fake>, Register) {
    let held = serde_json::json!([{
        "id": "3", "tag": way_in(), "name": "made", "kind": "http", "target": "x",
        "active": true, "heartbeat": null, "state": "up", "since": 1, "last_reading": 1,
    }])
    .to_string();
    let http = holding(&held);
    let mut ctx = installed(project, http.clone()).with_patience(std::time::Duration::ZERO);
    let beside = Reporting::holding(&[SHELF], Lifecycle::Running, Health::Healthy);
    ctx.seams.engine =
        Arc::new(crate::test_support::contracted_engine(&[WATCHER]).alongside(beside));
    let mut register = crate::app::plugins::read_or_empty(&ctx);
    assert!(register.record(shelf()).is_ok());
    let kept = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    assert!(record::keep(kept.as_deref(), &register).is_ok());
    (ctx, http, register)
}

/// Whether `said` names the monitor of [`SHELF`] and that its history goes with it.
fn names_it(said: Option<&str>) -> bool {
    said.is_some_and(|said| {
        said.contains("the household's way in to komga")
            && said.contains("history, which cannot be brought back")
    })
}

#[tokio::test]
async fn a_plugin_that_goes_takes_its_monitor_and_one_that_stays_keeps_it() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-losing");
    let (ctx, http, mut register) = machine(&project);

    let stays = losing(&ctx, &register).await;
    register.forget(SHELF);
    let goes = losing(&ctx, &register).await;
    let by_itself = losing(&ctx.by_itself(), &register).await;

    assert_eq!(stays, None);
    assert!(names_it(goes.as_deref()), "{goes:?}");
    assert!(
        by_itself
            .as_ref()
            .is_some_and(|said| said.contains("none was taken away")),
        "{by_itself:?}"
    );
    assert!(retired(&http).is_empty());
}

#[tokio::test(start_paused = true)]
async fn removing_a_plugin_names_its_monitor_before_and_after() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-removing");
    let (ctx, http, _) = machine(&project);
    let removing = |agreement| Asked::Remove {
        plugin: SHELF.to_owned(),
        consent: Consent {
            agreement,
            ..Consent::default()
        },
    };

    let read = plugins(&ctx, &removing(None)).await.ok();
    let before = read.as_ref().and_then(|one| one.watched.clone());
    assert!(names_it(before.as_deref()), "{before:?}");
    assert!(
        before.is_some_and(|said| said.contains("would lose")),
        "a reading takes nothing"
    );
    assert!(retired(&http).is_empty());

    let agreement = read.and_then(|one| one.agreement);
    let removed = plugins(&ctx, &removing(agreement)).await;

    let said = removed.map(|one| (one.removal.is_some_and(|one| one.removed), one.watched));
    assert!(
        matches!(&said, Ok((true, said)) if names_it(said.as_deref())),
        "{said:?}"
    );
    assert_eq!(retired(&http), [way_in()]);
}

#[tokio::test(start_paused = true)]
async fn a_household_host_changed_names_each_monitor_that_goes_with_it() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("watcher-host");
    let (ctx, http, mut register) = machine(&project);
    register.forget(SHELF);
    let kept = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    assert!(record::keep(kept.as_deref(), &register).is_ok());
    let moving = |agreement| Settling::Set {
        values: [(
            crate::config::HOUSEHOLD_HOST_SETTING.to_owned(),
            "192.168.1.20".to_owned(),
        )]
        .into(),
        secrets: std::collections::BTreeMap::new(),
        agreement,
    };

    let read = settled(&ctx, &moving(None)).await;
    let before = read.as_ref().and_then(|one| one.watched.clone());
    assert!(names_it(before.as_deref()), "{before:?}");
    assert!(retired(&http).is_empty());

    let agreement = read.and_then(|one| one.change).map(|one| one.agreement);
    let written = settled(&ctx, &moving(agreement)).await;

    let after = written.and_then(|one| one.watched);
    assert!(
        names_it(after.as_deref())
            && after
                .as_ref()
                .is_some_and(|said| said.contains("Taken away")),
        "{after:?}"
    );
    assert_eq!(retired(&http), [way_in()]);
}

/// What the settings come to once `asked` is carried out, where it is.
async fn settled(ctx: &Ctx, asked: &Settling) -> Option<crate::model::SettingsReport> {
    match crate::settings::run::settings(ctx, asked).await {
        Ok(crate::app::Outcome::Settings(report)) => Some(report),
        _ => None,
    }
}
