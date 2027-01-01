//! What is stored while an act on a plugin stands cut off: moved out of the way where the
//! plugin leaves, and kept where the version before it is put back.

use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::support::{Recording, spoke};

use super::super::{removal, removing};
use super::keeping::{
    EARLIER, NEWER, archived, cut_off, database, held, kept, machine, root, updated,
};
use super::undoing::{holding_accounts, last, moved, why};
use crate::app::Ctx;
use crate::app::plugins::aside::{self, Aside};
use crate::app::plugins::tests::undo;
use crate::archive::Fault;

/// What the household stored on the version that is on now.
const STORED: &str = "stored by the household since";

/// What the one thing moved out of the way beneath `ctx`'s root holds of the service, with
/// where it is.
fn left(ctx: &Ctx) -> Option<(String, Option<String>)> {
    let name = kept(ctx)
        .into_iter()
        .find(|one| one.starts_with("kiosk.left-"))?;
    let at = root(ctx).join(name);
    let copy = at.join("state/kiosk.tar.gz/config/kiosk/database.sqlite");
    Some((at.display().to_string(), std::fs::read_to_string(copy).ok()))
}

/// Everything a removal of the plugin says beyond what goes back.
async fn said_removing(ctx: &Ctx) -> String {
    let gone = removal(removing(ctx, "kiosk").await);
    let noted = gone.map(|one| one.went_back.noted).unwrap_or_default();
    let said: Vec<String> = noted.into_iter().map(|one| one.because.why()).collect();
    said.join("; ")
}

/// A machine whose undo put the older data on and could not be turned back, so what was stored
/// since the update is in the version it kept alone.
async fn stuck_undo(name: &str) -> Ctx {
    let ctx = moved(name).await;
    assert!(std::fs::write(database(&ctx), STORED).is_ok());
    let (ctx, _) = holding_accounts(ctx);
    let ctx = archived(ctx, |vault| {
        vault.extract = Err(Fault::new("the disk is full"));
        vault.unpacks = 1;
    });
    let refused = why(undo(&ctx, last(&ctx)).await.err());
    assert!(refused.contains("the disk is full"), "{refused}");
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    ctx
}

/// Removing a plugin over an undo that is stuck keeps the only copy of what was stored since
/// the update, and says so before it and after, with what a reinstall would start on.
#[tokio::test(start_paused = true)]
async fn a_removal_over_a_stuck_undo_keeps_what_was_stored_since() {
    let ctx = stuck_undo("departing-stuck").await;
    let refused = aside::mended(&ctx).await.err();
    let ways: Vec<String> = refused
        .iter()
        .flat_map(|one| &one.remedies)
        .map(|one| one.action.clone())
        .collect();
    assert!(
        ways.iter()
            .any(|one| one.contains("moved out of the way, not deleted")),
        "{ways:?}"
    );

    let mut rehearsing = ctx.clone();
    rehearsing.dry_run = true;
    let before = said_removing(&rehearsing).await;
    let at = root(&ctx).join("kiosk.coming").display().to_string();
    assert!(
        before.contains(&format!("1.3.0 with its data, is moved from {at}")),
        "{before}"
    );
    assert_eq!(kept(&ctx), vec!["kiosk", "kiosk.coming"]);

    let after = said_removing(&ctx).await;

    let (at, stored) = left(&ctx).unwrap_or_default();
    assert_eq!(stored.as_deref(), Some(STORED));
    assert!(
        after.contains(&at) && after.contains("is not deleted"),
        "{after}"
    );
    assert!(
        after.contains("installing kiosk again starts on it"),
        "{after}"
    );
    assert_eq!(kept(&ctx).len(), 1);
}

/// Of a version that holds the household's accounts, a removal says that what stays in the
/// plugin's directory may hold people who left, and what cannot be moved is named.
#[cfg(unix)]
#[tokio::test]
async fn a_removal_says_whose_accounts_may_stay_and_what_could_not_be_moved() {
    use std::os::unix::fs::PermissionsExt as _;

    let (ctx, _) = holding_accounts(moved("departing-unmoved").await);
    cut_off(&ctx);
    let mode =
        |mode| std::fs::set_permissions(root(&ctx), std::fs::Permissions::from_mode(mode)).is_ok();
    assert!(mode(0o500));

    let said = aside::forgotten(&ctx, "kiosk").map(|one| one.because.why());

    assert!(mode(0o700));
    let said = said.unwrap_or_default();
    assert!(said.contains("could not be moved out of the way"), "{said}");
    assert!(
        said.contains("people who have left the household"),
        "{said}"
    );
    assert_eq!(kept(&ctx), vec!["kiosk.coming"]);

    assert!(aside::forgotten(&ctx, "kiosk").is_some());
    assert!(left(&ctx).is_some());
    assert_eq!(aside::forgotten(&ctx, "kiosk"), None);
}

/// What was kept is moved out of the way and spoken of though nothing readable says which
/// version it is.
#[tokio::test]
async fn a_removal_keeps_a_version_whose_own_account_cannot_be_read() {
    let ctx = moved("departing-unnamed").await;
    cut_off(&ctx);
    assert!(std::fs::write(root(&ctx).join("kiosk.coming/about.json"), "no account").is_ok());

    let said = aside::forgotten(&ctx, "kiosk").map(|one| one.because.why());

    let said = said.unwrap_or_default();
    let (at, _) = left(&ctx).unwrap_or_default();
    assert!(
        said.contains(&format!("one version with its data, was moved to {at}")),
        "{said}"
    );
}

/// A machine whose update to 1.3.0 was cut off before it was recorded, the household having
/// stored something on that version, with what is said on it.
async fn cut_off_in_use(name: &str) -> (Ctx, Arc<Heard>) {
    let mut ctx = machine(name).await;
    assert!(updated(&ctx, name).await.is_some());
    cut_off(&ctx);
    let about = std::fs::read_to_string(root(&ctx).join("kiosk.coming/about.json"));
    let aside: Option<Aside> = about.ok().and_then(|text| serde_json::from_str(&text).ok());
    let mut register = crate::app::plugins::read_or_empty(&ctx);
    register.forget("kiosk");
    assert!(aside.is_some_and(|one| register.record(one.was).is_ok()));
    let record = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(record.as_deref(), &register).is_ok());
    assert!(std::fs::write(database(&ctx), STORED).is_ok());
    let heard = Arc::new(Heard::default());
    ctx.narrator = heard.clone();
    (ctx, heard)
}

/// Where the version an act that was cut off brought had come on, what it stored since is kept
/// before the older data is put over it, and where that is is said.
#[tokio::test]
async fn what_was_stored_since_an_act_was_cut_off_is_kept() {
    let (ctx, heard) = cut_off_in_use("departing-used").await;

    assert!(aside::mended(&ctx).await.is_ok());

    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    let (at, stored) = left(&ctx).unwrap_or_default();
    assert_eq!(stored.as_deref(), Some(STORED));
    let said = heard.said().join("; ");
    assert!(
        said.contains(&format!("since 1.3.0 came on is kept in {at}")),
        "{said}"
    );
    assert!(!said.contains("Accounts, passwords"), "{said}");
}

/// Where it cannot be kept the version before comes back all the same, and that it is gone is
/// said; a version that never came on, or stored nothing, leaves nothing.
#[tokio::test]
async fn what_cannot_be_kept_of_it_is_said_and_nothing_else_is_left() {
    let (ctx, heard) = cut_off_in_use("departing-full").await;
    let ctx = archived(ctx, |vault| {
        vault.write = Err(Fault::new("no room for it"));
    });
    let about = root(&ctx).join("kiosk.coming/about.json");
    let text = std::fs::read_to_string(&about).unwrap_or_default();
    let holding = text.replace("\"provides\":[]", "\"provides\":[\"identity.source\"]");
    assert!(std::fs::write(&about, holding).is_ok());

    assert!(aside::mended(&ctx).await.is_ok());

    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert_eq!(kept(&ctx), Vec::<String>::new());
    let said = heard.said().join("; ");
    assert!(said.contains("could not be kept and is gone"), "{said}");
    assert!(
        said.contains("somebody taken out of the household"),
        "{said}"
    );

    let (ctx, _) = cut_off_in_use("departing-unused").await;
    assert!(std::fs::remove_file(root(&ctx).join("kiosk.coming/came-on")).is_ok());
    assert!(aside::mended(&ctx).await.is_ok());
    assert_eq!(kept(&ctx), Vec::<String>::new());

    let (ctx, heard) = cut_off_in_use("departing-empty").await;
    let stack = super::super::stack_of(&ctx);
    for at in [
        crate::plugin::configuration(&stack, "kiosk"),
        crate::plugin::mount_tree(&stack, "kiosk"),
    ] {
        let _ = std::fs::remove_dir_all(at);
    }
    assert!(aside::mended(&ctx).await.is_ok());
    assert_eq!(kept(&ctx), Vec::<String>::new());
    assert!(
        !heard
            .said()
            .iter()
            .any(|line| line.contains("stored since"))
    );
}

/// Where the older data cannot be put back either, what was stored since stands and is not said
/// to be gone, and the next act keeps it before it puts the older data over it.
#[tokio::test]
async fn what_can_be_neither_kept_nor_written_over_is_kept_by_the_next_act() {
    let (ctx, heard) = cut_off_in_use("departing-neither").await;
    let ctx = archived(ctx, |vault| {
        vault.write = Err(Fault::new("no room for it"));
        vault.extract = Err(Fault::new("the disk is full"));
    });

    assert!(aside::mended(&ctx).await.is_err());

    assert_eq!(held(&ctx).as_deref(), Some(STORED));
    assert_eq!(kept(&ctx), vec!["kiosk.coming"]);
    let said = heard.said().join("; ");
    assert!(
        said.contains("what kiosk stored since 1.3.0 came on could not be kept yet"),
        "{said}"
    );
    assert!(!said.contains("is gone"), "{said}");

    let ctx = archived(ctx, |_| ());
    assert!(aside::mended(&ctx).await.is_ok());

    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    let (_, stored) = left(&ctx).unwrap_or_default();
    assert_eq!(stored.as_deref(), Some(STORED));
}

/// A version that cannot be marked as having come on is not started, and the one before it is
/// on again with its data.
#[tokio::test]
async fn a_version_that_cannot_be_marked_does_not_come_on() {
    let mut ctx = machine("departing-unmarked").await;
    let mark: PathBuf = root(&ctx).join("kiosk.coming/came-on/in-the-way");
    ctx.seams.runner = Arc::new(Recording::answering(Ok(spoke(""))).on("rm", move || {
        let _ = std::fs::create_dir_all(&mark);
    }));

    let failed = updated(&ctx, "departing-unmarked").await;

    let restored = failed.and_then(|one| one.restored);
    assert_eq!(
        restored.map(|back| (back.version, back.running)),
        Some(("1.2.0".to_owned(), true))
    );
    assert_ne!(held(&ctx).as_deref(), Some(NEWER));
    assert_eq!(kept(&ctx), Vec::<String>::new());
}
