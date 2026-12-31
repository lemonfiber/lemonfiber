//! Undoing an update whose earlier version stands in place of a service the stack runs itself
//! since: what that service stored is kept, and comes back where the undo does not hold.

use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::support::{refused as engine_refused, spoke, Keyed, Recording};

use super::super::{answering, on};
use super::keeping::{archived, database, files_in, held, kept, root, EARLIER};
use super::undoing::{describing, last, moved, why};
use crate::app::plugins::tests::undo;
use crate::app::Ctx;
use crate::archive::Fault;

/// What the stack's own service stored since the update.
const STACKS: &str = "stored by the stack's own service";

/// A machine updated to a version that has nothing of the service the earlier one ran in place
/// of the stack's own, which the stack runs since.
async fn given_back(name: &str) -> Ctx {
    let ctx = moved(name).await;
    describing(&ctx, |aside| {
        let placed = aside.pointer_mut("/was/services/0");
        if let Some(placed) = placed.and_then(serde_json::Value::as_object_mut) {
            placed.insert("replaces".to_owned(), "komga".into());
        }
    });
    let mut register = crate::app::plugins::read_or_empty(&ctx);
    let now = register.holds("komga").cloned().map(|mut now| {
        now.services.clear();
        now
    });
    register.forget("komga");
    assert!(now.is_some_and(|now| register.record(now).is_ok()));
    let record = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(record.as_deref(), &register).is_ok());
    assert!(std::fs::write(database(&ctx), STACKS).is_ok());
    ctx
}

/// The stack's own service stops before what it keeps is copied and written over, and the copy
/// holds what it stored; the rehearsal says that it stops.
#[tokio::test]
async fn what_the_stacks_own_service_stored_since_is_kept_by_the_undo() {
    let mut ctx = given_back("standing-in").await;
    let mut rehearsing = ctx.clone();
    rehearsing.dry_run = true;
    let would = undo(&rehearsing, last(&ctx)).await.unwrap_or_default();
    assert!(
        would.noted.iter().any(|one| one
            .because
            .why()
            .contains("komga: stopped, since komga 1.2.0 runs in its place")),
        "{would:?}"
    );
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = runner.clone();

    let undone = undo(&ctx, last(&ctx)).await;

    assert!(undone.is_ok(), "{:?}", undone.err());
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    let copied = files_in(&root(&ctx).join("komga/state/komga.tar.gz"));
    let data = copied.get("config/komga/database.sqlite");
    assert_eq!(data.map(String::as_str), Some(STACKS));
    let seen = runner.seen();
    let at = |verb: &str| {
        let carries = |argv: &Vec<String>, word: &str| argv.iter().any(|one| one == word);
        seen.iter()
            .position(|argv| carries(argv, verb) && carries(argv, "komga"))
    };
    assert!(at("stop").is_some() && at("stop") < at("up"), "{seen:?}");
}

/// Where the earlier version does not hold, what the stack's own service stored is back.
#[tokio::test]
async fn an_undo_that_does_not_hold_gives_the_stacks_own_service_its_data_back() {
    let ctx = given_back("standing-in-unheld")
        .await
        .with_http(answering(503));

    assert!(undo(&ctx, last(&ctx)).await.is_err());

    assert_eq!(held(&ctx).as_deref(), Some(STACKS));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
}

/// Where the data cannot go back when the undo is turned back, the stack's own service does not
/// start on what may be another version's.
#[tokio::test]
async fn the_stacks_own_service_stays_off_until_its_data_is_back() {
    let ctx = given_back("standing-in-unreturned").await;
    let mut ctx = archived(ctx, |vault| {
        vault.extract = Err(Fault::new("the disk is full"));
    });
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = runner.clone();

    let said = why(undo(&ctx, last(&ctx)).await.err());

    assert!(said.contains("the disk is full"), "{said}");
    assert!(kept(&ctx).contains(&"komga.coming".to_owned()));
    let seen = runner.seen();
    let carries = |argv: &[String], word: &str| argv.iter().any(|one| one == word);
    assert!(
        !seen
            .iter()
            .any(|argv| carries(argv, "up") && carries(argv, "komga")),
        "{seen:?}"
    );
}

/// Where the stack's own service does not stop nothing else is touched, and it is started
/// again, with what does not start said.
#[tokio::test]
async fn an_undo_that_cannot_stop_the_stacks_own_service_changes_nothing() {
    let mut ctx = given_back("standing-in-stuck").await;
    let heard = Arc::new(Heard::default());
    ctx.narrator = heard.clone();
    let runner = Keyed::answering(
        vec![
            ("stop", Ok(engine_refused("still in use"))),
            ("up", Ok(engine_refused("no"))),
        ],
        Ok(spoke("")),
    );
    ctx.seams.runner = runner.clone();

    let said = why(undo(&ctx, last(&ctx)).await.err());

    assert!(
        said.contains("stands in place of the stack's own komga"),
        "{said}"
    );
    assert!(said.contains("still in use"), "{said}");
    assert!(!runner.ran("rm"));
    assert!(heard
        .said()
        .iter()
        .any(|line| line.contains("komga: it did not come up again")));
    assert_eq!(held(&ctx).as_deref(), Some(STACKS));
    assert_eq!(kept(&ctx), vec!["komga"]);
}
