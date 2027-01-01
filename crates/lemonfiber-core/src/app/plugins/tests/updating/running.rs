//! What runs once an update is undone is the version the undo says is on, and what it takes to
//! say so.

use std::sync::{Arc, Mutex};

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::support::{Recording, Reporting, spoke};

use super::super::{PINNED, REPINNED, document, on, project_of};
use super::keeping::{EARLIER, NEWER, held, kept};
use super::undoing::{RUNS, behind_a_door, holding_accounts, image, last, moved};
use crate::app::Ctx;
use crate::app::plugins::tests::undo;
use crate::app::project::images_of;
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::media;

/// `ctx` on which the engine holds `earlier` for the version before the update, `newer` for the
/// one after it, and runs the plugin on [`RUNS`].
fn holding(ctx: Ctx, (earlier, newer): (&str, &str)) -> Ctx {
    let at = |digest: &str| format!("{}@{digest}", image(&ctx));
    let (first, second) = (at(PINNED), at(REPINNED));
    let ids = [(first.as_str(), earlier), (second.as_str(), newer)];
    ctx.with_images(Pulled::identifying(&ids))
}

/// The door is stopped and started again while the earlier version comes on, and the project
/// names that version at each of these.
#[tokio::test(start_paused = true)]
async fn the_door_opening_again_does_not_bring_the_newer_version_back_on() {
    let (mut ctx, _) = holding_accounts(behind_a_door(moved("running-door").await));
    media::moved_in(&ctx);
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["kiosk", "door"], Lifecycle::Running, Health::Healthy)
            .alongside(media::running()),
    );
    let mut ada = media::member("a7f3", "Ada", true);
    ada.access.administrator = true;
    let mut routes = vec![(media::identity("household"), vec![media::answered(&[&ada])])];
    routes.extend(media::household(&[], &ada, &[]));
    routes.push(("/api/v1/libraries", vec![Answer::reply(200, "[]")]));
    let mut ctx = ctx.with_http(Fake::by_path_in_turn(routes));
    let named: Arc<Mutex<Vec<bool>>> = Arc::default();
    let (project, seen) = (project_of(&ctx), Arc::clone(&named));
    let runner = Arc::new(Recording::answering(Ok(spoke(""))).on("up", move || {
        let text = std::fs::read_to_string(&project).unwrap_or_default();
        let _ = seen.lock().map(|mut all| all.push(text.contains(REPINNED)));
    }));
    ctx.seams.runner = runner.clone();

    let undone = undo(&ctx, last(&ctx)).await;

    assert!(undone.is_ok(), "{:?}", undone.err());
    let seen = named.lock().map(|all| all.clone()).unwrap_or_default();
    assert_eq!(seen, vec![false; 3], "{:?}", runner.seen());
    assert!(!document(&ctx).contains(REPINNED));
    let register = crate::app::plugins::read_or_empty(&ctx);
    let version = register.holds("kiosk").map(|one| one.version.as_str());
    assert_eq!(version, Some("1.2.0"));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
}

/// A project that names the newer version's image by the time the earlier one is started is
/// noticed, whatever the engine says of what runs.
#[tokio::test]
async fn an_undo_whose_project_names_the_newer_version_again_is_turned_back() {
    let mut ctx = moved("running-rewritten").await;
    let project = project_of(&ctx);
    let runner = Recording::answering(Ok(spoke(""))).on("up", move || {
        let text = std::fs::read_to_string(&project).unwrap_or_default();
        let _ = std::fs::write(&project, text.replace(PINNED, REPINNED));
    });
    ctx.seams.runner = Arc::new(runner);

    let refused = undo(&ctx, last(&ctx)).await.err();

    let said = format!("{refused:?}");
    assert!(
        said.contains("kiosk does not run on the image kiosk 1.2.0 has"),
        "{said}"
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
}

/// An undo after which another image runs than the earlier version has says so and brings the
/// newer version back; what was kept is kept still, so the same undo goes through afterwards
/// with the data as it was.
#[tokio::test]
async fn an_undo_that_leaves_another_image_running_is_turned_back_and_can_be_done_again() {
    let ctx = holding(moved("running-other").await, ("another", RUNS));
    let at = last(&ctx);

    let refused = undo(&ctx, at).await.err();

    let said = format!("{refused:?}");
    assert!(
        said.contains("kiosk does not run on the image kiosk 1.2.0 has"),
        "{said}"
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
    assert_eq!(kept(&ctx), vec!["kiosk"]);

    let ctx = holding(ctx, (RUNS, "another"));
    let undone = undo(&ctx, at).await;

    assert!(undone.is_ok(), "{:?}", undone.err());
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
}

/// Where the newer version does not come back on either, it is taken off again: nothing runs
/// on data that is not its own, and the next act tries once more.
#[tokio::test]
async fn where_neither_image_runs_the_plugin_is_taken_off_and_everything_kept() {
    let ctx = holding(moved("running-neither").await, ("another", "a third"));
    let mut ctx = ctx;
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = runner.clone();

    let refused = undo(&ctx, last(&ctx)).await.err();

    assert!(refused.is_some());
    assert_eq!(kept(&ctx), vec!["kiosk", "kiosk.coming"]);
    let last_act = runner.seen().into_iter().rev().find(|argv| {
        argv.iter()
            .any(|word| ["up", "rm"].contains(&word.as_str()))
    });
    assert!(
        last_act.is_some_and(|argv| argv.contains(&"rm".to_owned())),
        "{:?}",
        runner.seen()
    );
}

/// Where the engine does not say which image runs, the undo holds and says that nobody could
/// tell, with the command that shows it.
#[tokio::test(start_paused = true)]
async fn an_undo_after_which_the_image_cannot_be_told_holds_and_says_so() {
    let ctx = moved("running-untold").await;
    let ctx = ctx.with_images(Pulled::holding(Vec::new()));

    let undone = undo(&ctx, last(&ctx)).await;

    let untold = undone.iter().flat_map(|one| &one.unsettled);
    let said: Vec<String> = untold
        .filter(|one| one.step == "Checking which image kiosk runs")
        .map(|one| format!("{} {:?}", one.why.why(), one.remedy))
        .collect();
    assert_eq!(said.len(), 1, "{undone:?}");
    for part in ["kiosk 1.2.0 is what runs", PINNED, "ps --no-trunc"] {
        assert!(said.iter().all(|one| one.contains(part)), "{said:?}");
    }
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
}

/// No image is told by an engine that does not answer, and a container that runs one command
/// once is not the service's own.
#[tokio::test(start_paused = true)]
async fn what_runs_is_told_of_the_services_own_containers_alone() {
    let mut ctx = moved("running-engine").await;
    let services = ["kiosk".to_owned()];

    ctx.seams.engine = Arc::new(Reporting::absent());
    let silent = images_of(&ctx, &services).await;
    assert_eq!((silent.other, silent.untold), (vec![], services.to_vec()));

    let once = Reporting::holding(&["kiosk"], Lifecycle::Running, Health::Healthy);
    ctx.seams.engine = Arc::new(once.running_once());
    let once = images_of(&ctx, &services).await;
    assert!(once.other.is_empty() && once.untold.is_empty(), "{once:?}");
}
