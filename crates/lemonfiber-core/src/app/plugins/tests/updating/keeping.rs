//! The version an update takes off, kept with its data: put back where the update does not
//! hold or was cut off, and taken away when it is kept no longer.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::handing::Handing;
use lemonfiber_fixtures::support::{refused as engine_refused, spoke, Keyed, Recording, Reporting};

use super::super::{
    answering, counted, document, installing, journalled, next, on, project_of, proving, refusal,
    refused, removing, report, source, stack_of, update, updating, PROVING, REPINNED,
};
use crate::app::fixtures::FakeArchive;
use crate::app::plugins::aside::{self, Aside};
use crate::app::Ctx;
use crate::archive::Archiving;
use crate::journal::Kind;
use crate::ports::docker::{Health, Lifecycle};

/// What the service holds before the update, and what the newer version makes of it.
pub(super) const EARLIER: &str = "written by 1.2.0";
pub(super) const NEWER: &str = "carried forward by 1.3.0";

/// Where the versions kept are.
pub(super) fn root(ctx: &Ctx) -> PathBuf {
    crate::app::targets::layout(ctx)
        .map(|paths| paths.earlier())
        .unwrap_or_default()
}

/// Every version kept, by its directory's name.
pub(super) fn kept(ctx: &Ctx) -> Vec<String> {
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
pub(super) fn database(ctx: &Ctx) -> PathBuf {
    crate::plugin::configuration(&stack_of(ctx), "komga").join("database.sqlite")
}

/// The further files the newer version makes beside it.
pub(super) fn made(ctx: &Ctx) -> PathBuf {
    crate::plugin::mount_tree(&stack_of(ctx), "komga").join("cache")
}

/// What it holds.
pub(super) fn held(ctx: &Ctx) -> Option<String> {
    std::fs::read_to_string(database(ctx)).ok()
}

/// A machine with version 1.2.0 installed, whose service has written its database, a file
/// lemonfiber writes again beside it, and a starting file as shipped.
pub(super) async fn machine(name: &str) -> Ctx {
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
    let (project, written, made) = (project_of(&ctx), at, made(&ctx));
    ctx.seams.runner = Arc::new(Recording::answering(Ok(spoke(""))).on("up", move || {
        if std::fs::read_to_string(&project).is_ok_and(|text| text.contains(REPINNED)) {
            let _ = std::fs::write(&written, NEWER);
            let _ = std::fs::create_dir_all(&made);
            let _ = std::fs::write(made.join("index"), NEWER);
        }
    }));
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["komga"],
        Lifecycle::Running,
        Health::Healthy,
    ));
    ctx
}

/// The same, keeping its archives in its own layout with `change` made to what holds them.
pub(super) fn archived(ctx: Ctx, change: impl FnOnce(&mut FakeArchive)) -> Ctx {
    let mut vault = FakeArchive::carrying();
    change(&mut vault);
    let Some(paths) = crate::app::targets::layout(&ctx) else {
        unreachable!("the machine has a layout of its own")
    };
    ctx.with_archives(Archiving {
        paths,
        vault: Arc::new(vault),
    })
}

/// The same, with an engine that hands over and unpacks a service's own directories, `times`
/// more where that is said.
pub(super) fn handed(mut ctx: Ctx, times: Option<usize>) -> Ctx {
    let engine = Handing::willing();
    if let Some(times) = times {
        engine.stopping_after(times);
    }
    ctx.seams.trees = engine;
    ctx
}

/// How often the engine is asked for what a service keeps before any of it goes back: once to
/// measure it and once to copy it.
pub(super) const KEEPING: usize = 2;

/// Each file the archive at `at` holds, by its name in it.
pub(in crate::app::plugins::tests) fn files_in(at: &std::path::Path) -> BTreeMap<String, String> {
    let Ok(file) = std::fs::File::open(at) else {
        return BTreeMap::new();
    };
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(file));
    let entries = archive.entries().into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.header().entry_type().is_file())
        .map(|mut entry| {
            let name = entry.path().map(|path| path.display().to_string());
            let text = std::io::read_to_string(&mut entry);
            (name.unwrap_or_default(), text.unwrap_or_default())
        })
        .collect()
}

/// Write the archive at `at` again with `text` in its file `name`, or without that file.
pub(in crate::app::plugins::tests) fn rewritten(
    at: &std::path::Path,
    name: &str,
    text: Option<&str>,
) {
    let held = std::fs::read(at).unwrap_or_default();
    let mut read = tar::Archive::new(flate2::read::GzDecoder::new(held.as_slice()));
    let made = std::fs::File::create(at)
        .map(|file| flate2::write::GzEncoder::new(file, flate2::Compression::default()));
    let Ok(mut written) = made.map(tar::Builder::new) else {
        unreachable!("{} cannot be written again", at.display())
    };
    for mut entry in read.entries().into_iter().flatten().flatten() {
        let path = entry
            .path()
            .map(std::borrow::Cow::into_owned)
            .unwrap_or_default();
        let mut header = entry.header().clone();
        let mut bytes = Vec::new();
        assert!(std::io::copy(&mut entry, &mut bytes).is_ok());
        if path == std::path::Path::new(name) {
            let Some(text) = text else { continue };
            bytes = text.as_bytes().to_vec();
        }
        header.set_size(u64::try_from(bytes.len()).unwrap_or_default());
        assert!(written
            .append_data(&mut header, &path, bytes.as_slice())
            .is_ok());
    }
    let whole = written
        .into_inner()
        .and_then(flate2::write::GzEncoder::finish);
    assert!(whole.is_ok(), "{whole:?}");
}

/// Move the version kept back to where an update that has not held keeps it.
pub(super) fn cut_off(ctx: &Ctx) {
    let at = root(ctx);
    assert!(std::fs::rename(at.join("komga"), at.join("komga.coming")).is_ok());
}

/// What an update to 1.3.0 came to.
pub(super) async fn updated(ctx: &Ctx, name: &str) -> Option<crate::plugin::Update> {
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
        Some(BTreeMap::from([(
            "komga".to_owned(),
            vec!["config".to_owned()]
        )]))
    );
    let copied = files_in(&at.join("state/komga.tar.gz"));
    let names = [
        "config/komga/covers/one.jpg",
        "config/komga/database.sqlite",
    ];
    assert_eq!(
        copied,
        BTreeMap::from(names.map(|name| (name.to_owned(), EARLIER.to_owned())))
    );
    assert!(!at.join("state/komga.tar.spool").exists());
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
    assert_eq!(mode("komga/state/komga.tar.gz").ok(), Some(0o600));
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
    assert!(!made(&ctx).exists());
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(kept(&ctx), Vec::<String>::new());
}

/// A service that keeps no file yet is updated as any other, and has none again where the
/// update does not hold.
#[tokio::test]
async fn an_update_of_a_service_that_keeps_nothing_yet_puts_nothing_back() {
    let ctx = machine("kept-empty").await.with_http(answering(503));
    assert!(std::fs::remove_file(database(&ctx)).is_ok());
    let covers = database(&ctx).with_file_name("covers");
    assert!(std::fs::remove_dir_all(covers).is_ok());

    let failed = updated(&ctx, "kept-empty").await;

    assert_eq!(
        failed.and_then(|one| one.restored).map(|back| back.running),
        Some(true)
    );
    assert_eq!(held(&ctx), None);
    assert!(!made(&ctx).exists());
    assert_eq!(kept(&ctx), Vec::<String>::new());
}

/// Files another user owns are kept, and come back with that owner and their mode.
#[tokio::test]
async fn what_a_service_keeps_comes_back_with_its_owner_and_mode() {
    let mut ctx = machine("kept-owned").await.with_http(answering(503));
    let engine = Handing::willing();
    let root = (0, 0, 0o600);
    engine.give(&database(&ctx), root);
    ctx.seams.trees = engine.clone();

    assert!(updated(&ctx, "kept-owned").await.is_some());

    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert_eq!(engine.owner(&database(&ctx)), root);
    let config = stack_of(&ctx).join("config");
    let left: Vec<String> = std::fs::read_dir(config)
        .into_iter()
        .flatten()
        .flatten()
        .map(|one| one.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("komga."))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

/// What a service says it rebuilds is copied no more than a backup would.
#[tokio::test]
async fn what_a_service_rebuilds_is_not_kept() {
    let ctx = machine("kept-rebuilt").await;
    let record = super::super::record_of(&ctx);
    let mut register = crate::app::plugins::read_or_empty(&ctx);
    let mut was = register.installed().first().cloned();
    for placed in was.iter_mut().flat_map(|one| &mut one.services) {
        placed.fields.rebuilt = vec!["covers/one.jpg".to_owned()];
    }
    register.forget("komga");
    assert!(was.is_some_and(|one| register.record(one).is_ok()));
    assert!(crate::app::record::keep(Some(&record), &register).is_ok());

    assert!(updated(&ctx, "kept-rebuilt").await.is_some());

    let copied = files_in(&root(&ctx).join("komga/state/komga.tar.gz"));
    let names: Vec<&str> = copied.keys().map(String::as_str).collect();
    assert_eq!(names, ["config/komga/database.sqlite"]);
}

/// What a service keeps that cannot be read is no reason to update it without a copy.
#[tokio::test]
async fn an_update_of_a_service_whose_files_cannot_be_read_does_not_go_ahead() {
    let ctx = handed(machine("kept-shut").await, Some(0));

    let (code, _) = refused(updating(&ctx, &source("kept-shut-next", &next())).await);

    assert_eq!(code, "UPDATE-6");
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
}

#[tokio::test]
async fn an_update_whose_earlier_version_cannot_be_kept_does_not_go_ahead() {
    let ctx = handed(machine("kept-unread").await, Some(1));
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
    let _ = root(&ctx).parent().map(std::fs::create_dir_all);
    assert!(std::fs::write(root(&ctx), "in the way").is_ok());
    assert!(aside::begun(&ctx, "komga").is_err());

    let nowhere = crate::test_support::a_context().build();
    assert!(aside::begun(&nowhere, "komga").is_err());
    let aside = Aside {
        stamp,
        to: was.clone(),
        was,
        claimed: Vec::new(),
        credentials: BTreeMap::new(),
        state: BTreeMap::new(),
        weighs: BTreeMap::new(),
        started: BTreeMap::new(),
        withdrawn: Vec::new(),
        shut: Vec::new(),
    };
    aside::held(&nowhere, &aside);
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

/// The reading of an update of one plugin says until when it can be undone and what that sets
/// aside, or why nothing undoes it, and changes nothing.
#[tokio::test]
async fn the_reading_of_an_update_says_until_when_it_can_be_undone() {
    let mut ctx = machine("keeping-said").await;
    ctx.dry_run = true;
    for (days, irreversible, words) in [
        (
            "30",
            false,
            "1.11.0 is kept with its data for 30 days at most",
        ),
        ("0", true, "only restoring the backup"),
    ] {
        crate::test_support::settings_recorded(&ctx, &[("LEMONFIBER_PLUGIN_UNDO_DAYS", days)]);

        let read = updating(&ctx, &source("keeping-said-next", &next())).await;

        let steps = update(read).map(|one| one.steps).unwrap_or_default();
        assert_eq!(steps.len(), 1, "{steps:?}");
        assert!(
            steps
                .iter()
                .all(|one| one.irreversible == irreversible && one.because.contains(words)),
            "{steps:?}"
        );
    }
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(kept(&ctx), Vec::<String>::new());
}
