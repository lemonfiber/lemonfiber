//! A plugin that keeps what it stores in a second service, whose own image an update leaves as
//! it is: the two are kept and go back together.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::support::{Recording, Reporting, spoke};

use super::super::{
    PINNED, PROVING, REPINNED, answering, counted, installing, on, project_of, proving, source,
    stack_of, update, updating,
};
use super::keeping::{EARLIER, archived, cut_off_before_the_record, database, held};
use super::undoing::{identified, last, why};
use crate::app::Ctx;
use crate::app::plugins::aside;
use crate::app::plugins::tests::undo;
use crate::archive::Fault;
use crate::ports::docker::{Health, Lifecycle};

/// The second service, on an image no version here changes.
const STORE: &str = r#"[[service]]
id          = "kiosk-store"
name        = "Store"
image       = "example.invalid/store"
digest      = "sha256:2222222222222222222222222222222222222222222222222222222222222222"
tag         = "16.6"
criticality = "important"
memory_mib  = 64
config_path = "/config"

[[proof]]
service = "kiosk"
"#;

/// What the store holds before the update, and once the newer version wrote its own layout.
const OLDER: &str = "older layout";
const CARRIED: &str = "newer layout";

/// What stands where the earlier version started on what the newer one wrote.
const MISREAD: &str = "misread";

/// `version` with the store beside it.
fn paired(version: &str) -> String {
    version.replace("[[proof]]\n", STORE)
}

/// The next version, on another image of its own.
fn next() -> String {
    paired(&super::super::next())
}

/// Where the store keeps what it holds.
fn store(stack: &Path) -> PathBuf {
    crate::plugin::configuration(stack, "kiosk-store").join("data")
}

/// What it holds.
fn stored(ctx: &Ctx) -> String {
    std::fs::read_to_string(store(&stack_of(ctx))).unwrap_or_default()
}

/// Have the store hold `text`.
fn storing(ctx: &Ctx, text: &str) {
    assert!(std::fs::write(store(&stack_of(ctx)), text).is_ok());
}

/// What starts and ends the two: the newer version carries the store to its own layout, the
/// earlier one cannot read that, and the store writes the last of what it holds as it ends. The
/// engine here lists each container for good, so a start ends again what had ended.
fn running(ctx: &Ctx) -> Arc<Recording> {
    let (project, at) = (project_of(ctx), store(&stack_of(ctx)));
    let (ending, misread) = (at.clone(), stack_of(ctx).join(MISREAD));
    let runner = Recording::answering(Ok(spoke("")))
        .on("up", move || {
            let is_newer = std::fs::read_to_string(&project).is_ok_and(|it| it.contains(REPINNED));
            let holds = std::fs::read_to_string(&at).unwrap_or_default();
            if is_newer && holds.starts_with(OLDER) {
                let _ = std::fs::write(&at, CARRIED);
            }
            if !is_newer && holds.starts_with(CARRIED) {
                let _ = std::fs::write(&misread, "");
            }
        })
        .on("rm", move || {
            let holds = std::fs::read_to_string(&ending).unwrap_or_default();
            if !holds.ends_with(", closed") {
                let _ = std::fs::write(&ending, format!("{holds}, closed"));
            }
        });
    Arc::new(runner)
}

/// A machine with the earlier version and its store, both holding something, with what runs
/// them.
async fn machine(name: &str) -> (Ctx, Arc<Recording>) {
    let quiet = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = proving(name, quiet, answering(200));
    let installed = installing(&ctx, &source(name, &paired(PROVING))).await;
    assert_eq!(counted(installed), Some(1));
    assert!(std::fs::write(database(&ctx), EARLIER).is_ok());
    storing(&ctx, OLDER);
    let runner = running(&ctx);
    ctx.seams.runner = runner.clone();
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["kiosk", "kiosk-store"],
        Lifecycle::Running,
        Health::Healthy,
    ));
    (ctx, runner)
}

/// Whether an update to `version` holds.
async fn moved(ctx: &Ctx, name: &str, version: &str) -> Option<bool> {
    let done = update(updating(ctx, &source(&format!("{name}-next"), version)).await);
    done.map(|one| one.install.recorded)
}

/// Whether the earlier version ever started on what the newer one wrote.
fn misread(ctx: &Ctx) -> bool {
    stack_of(ctx).join(MISREAD).exists()
}

/// Each service whose containers `runner` was told to take off at once.
fn taken_off(runner: &Recording) -> Vec<Vec<String>> {
    let seen = runner.seen();
    let removals = seen
        .iter()
        .filter(|one| one.iter().any(|word| word == "rm"));
    removals
        .map(|one| {
            let named = one.iter().filter(|word| word.starts_with("kiosk"));
            named.cloned().collect()
        })
        .collect()
}

/// The earlier version finds its own layout after the undo, copied once both had ended, and
/// undoing the undo brings back what came in between.
#[tokio::test]
async fn a_store_the_newer_version_changed_goes_back_with_it() {
    let (ctx, runner) = machine("together-undone").await;
    assert_eq!(moved(&ctx, "together-undone", &next()).await, Some(true));
    assert_eq!(stored(&ctx), CARRIED);
    let first = taken_off(&runner).into_iter().next().unwrap_or_default();
    assert!(
        ["kiosk", "kiosk-store"]
            .iter()
            .all(|one| first.iter().any(|it| it == one)),
        "{first:?}"
    );
    storing(&ctx, "newer layout, a book more");
    let ctx = identified(ctx);

    let back = undo(&ctx, last(&ctx)).await;

    assert!(back.is_ok(), "{back:?}");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(stored(&ctx), "older layout, closed");
    assert!(!misread(&ctx));

    let again = undo(&ctx, last(&ctx)).await;

    assert!(again.is_ok(), "{again:?}");
    assert_eq!(stored(&ctx), "newer layout, a book more, closed");
}

/// An update that does not hold puts the store back before the earlier version starts.
#[tokio::test]
async fn a_failed_update_puts_the_store_back_too() {
    let (ctx, _) = machine("together-failed").await;
    let ctx = ctx.with_http(answering(503));

    assert_eq!(moved(&ctx, "together-failed", &next()).await, Some(false));

    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(stored(&ctx), "older layout, closed");
    assert!(!misread(&ctx));
}

/// The data of one is back and that of the other cannot be: nothing starts, and the next act
/// puts both back.
#[tokio::test]
async fn neither_goes_back_without_the_other() {
    let (ctx, _) = machine("together-half").await;
    assert_eq!(moved(&ctx, "together-half", &next()).await, Some(true));
    storing(&ctx, "newer layout, a book more");
    assert!(std::fs::write(database(&ctx), "since").is_ok());
    let mut ctx = archived(identified(ctx), |vault| {
        vault.unpacks = 1;
        vault.extract = Err(Fault::new("the disk is full"));
    });
    let runner = running(&ctx);
    ctx.seams.runner = runner.clone();

    let said = why(undo(&ctx, last(&ctx)).await.err());

    assert!(said.contains("the disk is full"), "{said}");
    assert!(!runner.ran("up"), "{:?}", runner.seen());

    let ctx = archived(ctx, |_| ());
    let mended = aside::mended(&ctx).await;
    assert!(mended.is_ok(), "{mended:?}");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert_eq!(held(&ctx).as_deref(), Some("since"));
    assert!(stored(&ctx).starts_with("newer layout, a book more"));
    assert!(!misread(&ctx));
}

/// An update that only drops a service changes no image: what the version on stored since is
/// kept all the same when it is undone, and is there again once that is undone.
#[tokio::test]
async fn what_came_after_an_update_that_only_dropped_a_service_is_not_lost() {
    let (ctx, _) = machine("together-dropped").await;
    let without = PROVING.replace("1.2.0", "1.3.0");
    assert_eq!(moved(&ctx, "together-dropped", &without).await, Some(true));
    assert!(std::fs::write(database(&ctx), "since").is_ok());
    let ctx = identified(ctx);

    let back = undo(&ctx, last(&ctx)).await;

    assert!(back.is_ok(), "{back:?}");
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert!(stored(&ctx).starts_with(OLDER));

    let again = undo(&ctx, last(&ctx)).await;

    assert!(again.is_ok(), "{again:?}");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.3.0"));
    assert_eq!(held(&ctx).as_deref(), Some("since"));
    assert!(super::super::document(&ctx).contains(PINNED));
}

/// A mark that names one of the two services says nothing of the other: what lies in a directory
/// of that one nobody says whose it is, is put aside too.
#[tokio::test]
async fn a_mark_of_one_service_does_not_give_up_the_files_of_the_other() {
    let (mut ctx, _) = machine("together-marked").await;
    let mount = "[[service.mount]]\nfrom = \"shelf\"\nto = \"/shelf\"\n\n[[service]]\nid          = \"kiosk-store\"";
    let version = next().replace("[[service]]\nid          = \"kiosk-store\"", mount);
    assert_eq!(moved(&ctx, "together-marked", &version).await, Some(true));
    let shelf = crate::plugin::mount_tree(&stack_of(&ctx), "kiosk").join("shelf");
    assert!(std::fs::create_dir_all(&shelf).is_ok());
    assert!(std::fs::write(shelf.join("a.epub"), "a book").is_ok());
    cut_off_before_the_record(&ctx, Some("kiosk-store"));
    let heard = Arc::new(Heard::default());
    ctx.narrator = heard.clone();

    let mended = aside::mended(&ctx).await;

    assert!(mended.is_ok(), "{mended:?}");
    let tree = stack_of(&ctx).join("mounts");
    let put: Vec<PathBuf> = std::fs::read_dir(tree)
        .into_iter()
        .flatten()
        .flatten()
        .map(|one| one.path().join("shelf"))
        .filter(|at| at.join("a.epub").is_file())
        .collect();
    let said = heard.said();
    assert_eq!(put.len(), 1, "{said:?}");
    let is_named = |at: &PathBuf| {
        let at = at.display().to_string();
        said.iter().any(|line| line.contains(&at))
    };
    assert!(put.iter().all(is_named), "{put:?}: {said:?}");
}
