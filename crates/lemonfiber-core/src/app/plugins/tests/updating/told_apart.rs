//! An update to another release of the program under the plugin's own version number, and its
//! undo: every text about them tells the two versions apart.

use std::path::Path;
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::pulled::Pulled;

use super::super::{PINNED, REPINNED, answering, next, source, undo, update, updating};
use super::keeping::{archived, cut_off, machine};
use super::undoing::{RUNS, image, last, why};
use crate::app::Ctx;
use crate::app::plugins::aside;
use crate::archive::Fault;
use crate::journal::Action;

/// What the version installed first and the one it is updated to are called.
const WAS: &str = "1.2.0 (Kiosk 1.11.0)";
const IS: &str = "1.2.0 (Kiosk 1.12.0)";

/// A machine updated to another release under one version number, what the update came to,
/// and what was said aloud.
async fn moved(
    name: &str,
    change: impl FnOnce(Ctx) -> Ctx,
) -> (Ctx, Option<crate::plugin::Update>, Arc<Heard>) {
    let heard = Arc::new(Heard::default());
    let ctx = change(machine(name).await).with_narrator(heard.clone());
    let same = next().replace("1.3.0", "1.2.0");
    let came = update(updating(&ctx, &source(&format!("{name}-next"), &same)).await);
    let ids: Vec<(String, &str)> = [PINNED, REPINNED]
        .iter()
        .map(|digest| (format!("{}@{digest}", image(&ctx)), RUNS))
        .collect();
    let ids: Vec<(&str, &str)> = ids.iter().map(|(at, id)| (at.as_str(), *id)).collect();
    (ctx.with_images(Pulled::identifying(&ids)), came, heard)
}

/// What the history says each update of the plugin did, the newest first.
fn history(ctx: &Ctx) -> Vec<String> {
    let report = crate::app::history::history(ctx).ok();
    let changes = report.into_iter().flat_map(|one| one.changes);
    changes
        .map(|one| one.did)
        .filter(|did| did.starts_with("moved from"))
        .collect()
}

#[tokio::test]
async fn an_update_under_one_number_and_its_undo_say_which_release_is_which() {
    let (ctx, came, heard) = moved("apart-held", |ctx| ctx).await;

    assert_eq!(
        came.map(|one| (one.from, one.to, one.install.recorded)),
        Some((WAS.to_owned(), IS.to_owned(), true))
    );
    let updating = format!("updating kiosk from {WAS} to {IS} stops kiosk");
    assert!(heard.said().iter().any(|one| one.starts_with(&updating)));
    let forward = format!("moved from {WAS} to {IS}");
    assert_eq!(history(&ctx), vec![forward.clone()]);

    let back = undo(&ctx, last(&ctx)).await.unwrap_or_default();

    assert_eq!(
        back.update.map(|one| (one.from, one.to)),
        Some((IS.to_owned(), WAS.to_owned()))
    );
    assert!(back.reversed.iter().any(|one| one.action
        == Action::Repin {
            previous: WAS.to_owned(),
            current: IS.to_owned(),
        }));
    let said = heard.said();
    let undoing = format!("putting kiosk back from {IS} to {WAS}: ");
    let undoing = said.iter().find(|one| one.starts_with(&undoing));
    let until = format!("kiosk: stopped until {WAS} is on");
    assert!(undoing.is_some_and(|one| one.contains(&until)), "{said:?}");
    let mut both = history(&ctx);
    both.sort();
    assert_eq!(both, vec![forward, format!("moved from {IS} to {WAS}")]);
}

/// Where the newer release does not hold, what is on again is said by its own release.
#[tokio::test]
async fn a_release_that_does_not_hold_names_the_one_that_is_on_again() {
    let (ctx, came, _) = moved("apart-unheld", |ctx| ctx.with_http(answering(503))).await;
    let restored = came.and_then(|one| one.restored).map(|one| one.version);
    assert_eq!(restored.as_deref(), Some(WAS));
    assert!(history(&ctx).is_empty());

    let (mut ctx, _, _) = moved("apart-unheld-undo", |ctx| ctx).await;
    ctx = ctx.with_http(answering(503));
    let said = why(undo(&ctx, last(&ctx)).await.err());
    assert!(
        said.contains(&format!("{WAS} was put back on and did not hold")),
        "{said}"
    );
    assert!(said.contains(&format!("kiosk {IS} is on again")), "{said}");
}

/// An update cut off half-way says which release goes back on, and which it was to bring.
#[tokio::test]
async fn an_update_cut_off_names_both_releases() {
    let (ctx, _, heard) = moved("apart-cut", |ctx| {
        archived(ctx, |vault| {
            vault.extract = Err(Fault::new("the disk is full"));
        })
        .with_http(answering(503))
    })
    .await;

    let refused = aside::mended(&ctx).await.err();

    let said = heard.said();
    let mending =
        format!("an update of kiosk to {IS} was cut off: {WAS} is put back on, with its data");
    assert!(said.contains(&mending), "{said:?}");
    assert_eq!(
        refused.map(|one| one.summary),
        Some(format!(
            "An update of kiosk to {IS} was cut off, and {WAS} could not be put back yet"
        ))
    );
}

/// Write the change record at `journal` again with its updates under their numbers alone, as
/// an earlier lemonfiber kept them.
fn numbered_alone(journal: &Path) {
    let text = std::fs::read_to_string(journal).unwrap_or_default();
    let older = text.replace(WAS, "1.2.0").replace(IS, "1.2.0");
    assert_ne!(older, text);
    assert!(std::fs::write(journal, older).is_ok());
}

/// A change record of before the releases were kept in it reads as it was written, its update
/// can still be undone, and finishing that update does not say it a second time.
#[tokio::test]
async fn a_change_record_that_holds_the_numbers_alone_is_read_still() {
    let (ctx, _, _) = moved("apart-older", |ctx| ctx).await;
    let journal = crate::app::targets::layout(&ctx).map(|paths| paths.journal());
    numbered_alone(&journal.unwrap_or_default());

    cut_off(&ctx);
    assert!(aside::mended(&ctx).await.is_ok());

    assert_eq!(history(&ctx), vec!["moved from 1.2.0 to 1.2.0".to_owned()]);
    let back = undo(&ctx, last(&ctx)).await.unwrap_or_default();
    assert_eq!(
        back.update.map(|one| (one.from, one.to)),
        Some((IS.to_owned(), WAS.to_owned()))
    );
}
