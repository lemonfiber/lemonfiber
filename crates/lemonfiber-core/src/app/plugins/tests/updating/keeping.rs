//! The version an update takes off, kept with its data: put back where the update does not
//! hold or was cut off, and taken away when it is kept no longer.

use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::support::{refused as engine_refused, spoke, Keyed, Recording, Reporting};

use super::super::{
    answering, counted, document, installing, journalled, next, on, project_of, proving, refusal,
    refused, removing, report, source, stack_of, update, updating, PROVING, REPINNED,
};
use crate::app::fixtures::{archiving, FakeArchive};
use crate::app::plugins::aside::{self, Aside};
use crate::app::{dispatch, Command, Ctx};
use crate::archive::Fault;
use crate::journal::Kind;
use crate::ports::docker::{Health, Lifecycle};

/// What the service holds before the update, and what the newer version makes of it.
const EARLIER: &str = "written by 1.2.0";
const NEWER: &str = "carried forward by 1.3.0";

/// Where the versions kept are.
fn root(ctx: &Ctx) -> PathBuf {
    crate::app::targets::layout(ctx)
        .map(|paths| paths.earlier())
        .unwrap_or_default()
}

/// Every version kept, by its directory's name.
fn kept(ctx: &Ctx) -> Vec<String> {
    let mut kept: Vec<String> = std::fs::read_dir(root(ctx))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|one| one.path().is_dir())
        .map(|one| one.file_name().to_string_lossy().into_owned())
        .collect();
    kept.sort();
    kept
}

/// The service's own database.
fn database(ctx: &Ctx) -> PathBuf {
    crate::plugin::configuration(&stack_of(ctx), "komga").join("database.sqlite")
}

/// What it holds.
fn held(ctx: &Ctx) -> Option<String> {
    std::fs::read_to_string(database(ctx)).ok()
}

/// A machine with version 1.2.0 installed, whose service has written its database, a file
/// lemonfiber writes again beside it, and a starting file as shipped.
async fn machine(name: &str) -> Ctx {
    let mut ctx = proving(
        name,
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    );
    assert_eq!(
        counted(installing(&ctx, &source(name, PROVING)).await),
        Some(1)
    );
    let at = database(&ctx);
    assert!(std::fs::write(&at, EARLIER).is_ok());
    assert!(std::fs::write(at.with_file_name("upstream.json"), "{}").is_ok());
    let covers = at.with_file_name("covers");
    assert!(std::fs::create_dir_all(&covers).is_ok());
    assert!(std::fs::write(covers.join("one.jpg"), EARLIER).is_ok());
    let shipped = crate::app::plugins::kept::root(&ctx, "komga")
        .unwrap_or_default()
        .join("config/komga");
    assert!(std::fs::create_dir_all(&shipped).is_ok());
    assert!(std::fs::write(shipped.join("start.yml"), "a").is_ok());
    let (project, written) = (project_of(&ctx), at);
    ctx.seams.runner = Arc::new(Recording::answering(Ok(spoke(""))).on("up", move || {
        if std::fs::read_to_string(&project).is_ok_and(|text| text.contains(REPINNED)) {
            let _ = std::fs::write(&written, NEWER);
        }
    }));
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["komga"],
        Lifecycle::Running,
        Health::Healthy,
    ));
    ctx
}

/// The same, keeping its archives with `change` made to what holds them.
fn archived(ctx: Ctx, change: impl FnOnce(&mut FakeArchive)) -> Ctx {
    let mut vault = FakeArchive::carrying();
    change(&mut vault);
    ctx.with_archives(archiving(&Arc::new(vault)))
}

/// Move the version kept back to where an update that has not held keeps it.
fn cut_off(ctx: &Ctx) {
    let at = root(ctx);
    assert!(std::fs::rename(at.join("komga"), at.join("komga.coming")).is_ok());
}

/// What an update to 1.3.0 came to.
async fn updated(ctx: &Ctx, name: &str) -> Option<crate::plugin::Update> {
    update(updating(ctx, &source(&format!("{name}-next"), &next())).await)
}

#[tokio::test]
async fn an_update_that_holds_keeps_the_version_it_replaced_with_its_data() {
    let ctx = machine("kept-held").await;

    let done = updated(&ctx, "kept-held").await;

    assert_eq!(done.map(|one| one.install.recorded), Some(true));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
    assert_eq!(kept(&ctx), vec!["komga"]);
    let at = root(&ctx).join("komga");
    let about = std::fs::read_to_string(at.join("about.json")).unwrap_or_default();
    let aside: Option<Aside> = serde_json::from_str(&about).ok();
    assert_eq!(
        aside
            .as_ref()
            .map(|one| (one.was.version.as_str(), one.to.version.as_str())),
        Some(("1.2.0", "1.3.0"))
    );
    assert_eq!(
        aside.as_ref().map(|one| one.state.clone()),
        Some(vec!["komga".to_owned()])
    );
    let copy = at.join("state/komga.tar.gz/config/komga");
    assert_eq!(
        std::fs::read_to_string(copy.join("database.sqlite")).ok(),
        Some(EARLIER.to_owned())
    );
    assert!(!copy.join("upstream.json").exists());
    assert!(copy.join("covers/one.jpg").exists());
    assert_eq!(
        std::fs::read_to_string(at.join("shipped/config/komga/start.yml")).ok(),
        Some("a".to_owned())
    );
    let runs = journalled(&ctx);
    let moved = runs
        .iter()
        .find(|change| matches!(change.kind, Kind::Updated { .. }));
    assert_eq!(moved.map(|one| one.at), aside.map(|one| one.stamp));
    assert!(runs
        .iter()
        .any(|change| moved.is_some_and(|one| one.at > change.at)));
}

#[cfg(unix)]
#[tokio::test]
async fn what_is_kept_is_readable_by_its_owner_alone_and_holds_no_link() {
    use std::os::unix::fs::PermissionsExt as _;
    let ctx = machine("kept-private").await;
    let link = crate::app::plugins::kept::root(&ctx, "komga")
        .unwrap_or_default()
        .join("config/komga/linked.yml");
    assert!(std::os::unix::fs::symlink("start.yml", link).is_ok());
    assert!(updated(&ctx, "kept-private").await.is_some());

    let mode = |at: &str| {
        std::fs::metadata(root(&ctx).join(at)).map(|meta| meta.permissions().mode() & 0o777)
    };
    assert_eq!(mode("").ok(), Some(0o700));
    assert_eq!(mode("komga/about.json").ok(), Some(0o600));
    assert_eq!(
        mode("komga/shipped/config/komga/start.yml").ok(),
        Some(0o600)
    );
    let linked = root(&ctx).join("komga/shipped/config/komga/linked.yml");
    assert!(linked.symlink_metadata().is_err());
}

#[tokio::test]
async fn an_update_that_does_not_hold_puts_the_data_back_with_the_version() {
    let ctx = machine("kept-unproved").await.with_http(answering(503));

    let failed = updated(&ctx, "kept-unproved").await;

    assert_eq!(
        failed
            .and_then(|one| one.restored)
            .map(|back| (back.version, back.placed, back.running)),
        Some(("1.2.0".to_owned(), true, true))
    );
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(kept(&ctx), Vec::<String>::new());
}

#[tokio::test]
async fn an_update_whose_earlier_version_cannot_be_kept_does_not_go_ahead() {
    let ctx = archived(machine("kept-unread").await, |vault| {
        vault.write = Err(Fault::new("permission denied"));
    });
    let at = source("kept-unread-next", &next());

    let (code, _) = refused(updating(&ctx, &at).await);
    assert_eq!(code, "UPDATE-6");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert!(!document(&ctx).contains(REPINNED));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert_eq!(kept(&ctx), Vec::<String>::new());

    let mut down = ctx;
    down.seams.runner = Keyed::answering(vec![("up", Ok(engine_refused("no")))], Ok(spoke("")));
    let (code, said) = refused(updating(&down, &at).await);
    assert_eq!(code, "UPDATE-4");
    assert!(said.contains("Nothing was updated"), "{said}");
}

#[tokio::test]
async fn an_update_without_room_for_the_copy_or_anywhere_to_keep_it_is_refused() {
    let at = source("kept-roomless-next", &next());
    let full = archived(machine("kept-roomless").await, |vault| {
        vault.space = Ok(crate::archive::Space {
            needed: 10,
            available: 10,
        });
    });
    assert_eq!(refusal(updating(&full, &at).await), "UPDATE-6");
    let mut nowhere = full;
    nowhere.archives = None;
    assert_eq!(refusal(updating(&nowhere, &at).await), "UPDATE-6");
}

/// What cannot be written, or cannot be read, is never taken for kept, and on a machine with
/// no directories of its own there is nothing to keep.
#[tokio::test]
async fn a_version_that_cannot_be_kept_whole_is_not_kept_at_all() {
    let ctx = machine("kept-blocked").await;
    let was = crate::app::plugins::read_or_empty(&ctx)
        .installed()
        .first()
        .cloned()
        .unwrap_or_else(|| crate::test_support::an_installed("komga", Vec::new()));
    let stack = stack_of(&ctx);
    let shipped = crate::app::plugins::kept::root(&ctx, "komga").unwrap_or_default();
    assert!(std::fs::remove_dir_all(&shipped).is_ok());
    assert!(std::fs::write(&shipped, "not a directory").is_ok());

    let stamp = crate::instant::Instant::from_seconds(1);
    let made = aside::kept(&ctx, (&was, &was), &stack, stamp).await;
    assert!(made.is_err());
    assert_eq!(kept(&ctx), Vec::<String>::new());

    let _ = std::fs::remove_dir_all(root(&ctx));
    assert!(std::fs::write(root(&ctx), "in the way").is_ok());
    assert!(aside::alone(&ctx, "komga").is_err());

    let nowhere = crate::test_support::a_context().build();
    assert!(aside::alone(&nowhere, "komga").is_err());
    let aside = Aside {
        stamp,
        to: was.clone(),
        was,
        claimed: Vec::new(),
        credentials: std::collections::BTreeMap::new(),
        state: Vec::new(),
        withdrawn: Vec::new(),
    };
    aside::held(&nowhere, &aside);
}

#[tokio::test]
async fn data_that_cannot_go_back_is_tried_again_by_the_next_act_before_anything_starts() {
    let ctx = archived(machine("kept-stuck").await, |vault| {
        vault.extract = Err(Fault::new("the disk is full"));
    })
    .with_http(answering(503));

    let failed = updated(&ctx, "kept-stuck").await;

    let said = failed
        .as_ref()
        .and_then(|one| one.install.reversed.as_ref())
        .map(|back| back.left.clone())
        .unwrap_or_default();
    assert!(said
        .iter()
        .any(|one| one.because.contains("the disk is full")));
    assert_eq!(
        failed
            .and_then(|one| one.restored)
            .map(|back| (back.placed, back.running)),
        Some((false, false))
    );
    assert_eq!(kept(&ctx), vec!["komga.coming"]);

    let refused = dispatch(Command::Undo { run: None }, &ctx).await.err();
    assert_eq!(
        refused.as_ref().map(|one| one.code.to_string()).as_deref(),
        Some("UPDATE-8")
    );
    assert!(dispatch(Command::Version, &ctx).await.is_ok());

    let mut absent = archived(ctx, |_| ());
    absent.seams.engine = Arc::new(Reporting::absent());
    let unseen = aside::mended(&absent).await.err();
    assert!(unseen
        .and_then(|one| one.detail)
        .is_some_and(|why| why.contains("what runs could not be read")));

    let mut there = absent;
    there.seams.engine = Arc::new(Reporting::holding(
        &["komga"],
        Lifecycle::Running,
        Health::Healthy,
    ));
    there.dry_run = true;
    assert!(aside::mended(&there).await.is_ok());
    assert_eq!(kept(&there), vec!["komga.coming"]);

    there.dry_run = false;
    let heard = Arc::new(Heard::default());
    there.narrator = heard.clone();
    assert!(aside::mended(&there).await.is_ok());
    assert!(heard
        .said()
        .iter()
        .any(|line| line.contains("1.2.0 is put back on, with its data")));
    assert_eq!(held(&there).as_deref(), Some(EARLIER));
    assert!(!document(&there).contains(REPINNED));
    assert_eq!(kept(&there), Vec::<String>::new());
}

#[tokio::test]
async fn data_is_not_put_back_under_a_container_that_still_runs() {
    let mut ctx = machine("kept-running").await.with_http(answering(503));
    let project = project_of(&ctx);
    ctx.seams.runner = Arc::new(Recording::answering(Ok(spoke(""))).but_while(
        "rm",
        move || std::fs::read_to_string(&project).is_ok_and(|text| text.contains(REPINNED)),
        engine_refused("still in use"),
    ));
    let failed = updated(&ctx, "kept-running").await;

    assert_eq!(
        failed.and_then(|one| one.restored).map(|back| back.placed),
        Some(false)
    );
    assert_eq!(kept(&ctx), vec!["komga.coming"]);
}

/// A machine that restarted in the middle of an update has it put back by the start of its
/// boot, which waits for the engine first; an engine that never comes is said as that, and a
/// version that cannot be put back is a boot that failed.
#[tokio::test(start_paused = true)]
async fn the_start_of_a_boot_puts_an_update_that_was_cut_off_back() {
    let stuck = |vault: &mut FakeArchive| vault.extract = Err(Fault::new("the disk is full"));
    let ctx = archived(machine("kept-booted").await, stuck).with_http(answering(503));
    assert!(updated(&ctx, "kept-booted").await.is_some());
    assert_eq!(kept(&ctx), vec!["komga.coming"]);
    let mut returning = crate::autostart::Returning::default().answering(true);
    returning.started(&["library".to_owned()]);
    crate::autostart::run::save(&ctx, &returning);

    let mut absent = ctx.clone();
    absent.seams.engine = Arc::new(Reporting::absent());
    let nothing = dispatch(Command::AtBoot, &absent).await;
    assert!(nothing.is_ok(), "{nothing:?}");
    assert_eq!(kept(&ctx), vec!["komga.coming"]);

    let refused = dispatch(Command::AtBoot, &ctx).await.err();
    assert_eq!(
        refused.map(|one| one.code.to_string()).as_deref(),
        Some("UPDATE-8")
    );
    assert!(crate::app::conditions::load(&ctx)
        .get(crate::app::boot::CHECK)
        .is_some());

    let mut waking = archived(ctx, |_| ());
    waking.seams.engine = Arc::new(
        Reporting::holding(&["komga"], Lifecycle::Running, Health::Healthy).waking_after(3),
    );
    let _ = dispatch(Command::AtBoot, &waking).await;
    assert_eq!(held(&waking).as_deref(), Some(EARLIER));
    assert!(!document(&waking).contains(REPINNED));
    assert_eq!(kept(&waking), Vec::<String>::new());
}

#[tokio::test]
async fn an_update_cut_off_once_it_was_recorded_is_finished() {
    let ctx = machine("kept-finished").await;
    assert!(updated(&ctx, "kept-finished").await.is_some());
    cut_off(&ctx);

    assert!(aside::mended(&ctx).await.is_ok());

    assert_eq!(kept(&ctx), vec!["komga"]);
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
}

#[tokio::test]
async fn what_an_update_left_of_a_plugin_no_longer_installed_goes() {
    let ctx = machine("kept-gone").await;
    assert!(updated(&ctx, "kept-gone").await.is_some());
    cut_off(&ctx);
    assert!(std::fs::remove_file(super::super::record_of(&ctx)).is_ok());

    assert!(aside::mended(&ctx).await.is_ok());

    assert_eq!(kept(&ctx), Vec::<String>::new());
}

#[tokio::test]
async fn a_copy_cut_off_goes_but_not_while_an_update_runs() {
    let ctx = machine("kept-partial").await;
    assert!(std::fs::create_dir_all(root(&ctx).join("komga.coming/state")).is_ok());

    let running = aside::alone(&ctx, "komga");
    assert!(running.is_ok());
    assert!(aside::mended(&ctx).await.is_ok());
    assert_eq!(kept(&ctx), vec!["komga.coming"]);
    let at = source("kept-partial-next", &next());
    assert_eq!(refusal(updating(&ctx, &at).await), "UPDATE-7");

    drop(running);
    assert!(aside::mended(&ctx).await.is_ok());
    assert_eq!(kept(&ctx), Vec::<String>::new());
}

/// The version kept goes at once where the operator keeps none, after the days they named,
/// and otherwise with the update's own entry on the change record.
#[tokio::test]
async fn the_version_kept_goes_when_the_operator_says() {
    let recorded = |ctx: &Ctx, days: &str| {
        crate::test_support::settings_recorded(ctx, &[("LEMONFIBER_PLUGIN_UNDO_DAYS", days)]);
    };
    let none = machine("kept-none").await;
    recorded(&none, "0");
    assert!(updated(&none, "kept-none").await.is_some());
    assert_eq!(kept(&none), Vec::<String>::new());

    let mut days = machine("kept-days").await;
    recorded(&days, "3");
    assert!(updated(&days, "kept-days").await.is_some());
    aside::swept(&days);
    assert_eq!(kept(&days), vec!["komga"]);
    let later = days.stamp().later(4 * crate::instant::DAY);
    days.seams.clock = lemonfiber_fixtures::ports::Stopped::at(later.seconds());
    aside::swept(&days);
    assert_eq!(kept(&days), Vec::<String>::new());

    let history = machine("kept-history").await;
    assert!(updated(&history, "kept-history").await.is_some());
    aside::swept(&history);
    assert_eq!(kept(&history), vec!["komga"]);
    let journal = crate::app::targets::layout(&history).map(|paths| paths.journal());
    assert!(journal.is_some_and(|at| std::fs::write(at, "").is_ok()));
    aside::swept(&history);
    assert_eq!(kept(&history), Vec::<String>::new());
}

#[tokio::test]
async fn removing_a_plugin_that_was_updated_takes_the_version_kept_with_it() {
    let ctx = machine("kept-removed").await;
    assert!(updated(&ctx, "kept-removed").await.is_some());

    let gone = report(removing(&ctx, "komga").await).and_then(|one| one.removal);

    assert_eq!(gone.map(|one| one.removed), Some(true));
    assert_eq!(kept(&ctx), Vec::<String>::new());
}

#[tokio::test]
async fn an_update_is_not_put_back_as_a_run_of_files() {
    let ctx = machine("kept-undone").await;
    assert!(updated(&ctx, "kept-undone").await.is_some());
    let run = journalled(&ctx)
        .iter()
        .find(|change| matches!(change.kind, Kind::Updated { .. }))
        .map(|change| change.at);

    let refused = crate::app::putting_back::undo(&ctx, run).await.err();

    assert_eq!(
        refused.map(|one| one.code.to_string()).as_deref(),
        Some("UNDO-3")
    );
    assert!(document(&ctx).contains(REPINNED));
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));
}
