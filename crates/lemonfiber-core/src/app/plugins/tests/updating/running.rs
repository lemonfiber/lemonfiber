//! What runs once an update is undone is the version the undo says is on, and what it takes to
//! say so.

use std::sync::{Arc, Mutex};

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::support::{spoke, Recording, Reporting};

use super::super::{document, on, project_of, PINNED, REPINNED};
use super::keeping::{held, kept, EARLIER, NEWER};
use super::undoing::{behind_a_door, holding_accounts, image, last, moved, RUNS};
use crate::app::putting_back::undo;
use crate::app::Ctx;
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
        Reporting::holding(&["komga", "door"], Lifecycle::Running, Health::Healthy)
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
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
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
        said.contains("komga does not run on the image komga 1.2.0 has"),
        "{said}"
    );
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
    assert_eq!(kept(&ctx), vec!["komga"]);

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
    assert_eq!(kept(&ctx), vec!["komga", "komga.coming"]);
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
