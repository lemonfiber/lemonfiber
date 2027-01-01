use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::support::{Question, Recording, Reporting, spoke};
use lemonfiber_ports::docker::{ENTRY_LABEL, Health, Lifecycle};

use super::{Given, cleared, given, renewed, runs, set, taken_up};
use crate::app::Ctx;
use crate::journal::Kind;
use crate::plugin::Installed;
use crate::test_support::egress::recorded;

/// The dashboard, by its plugin and its service alike.
const PAGE: &str = "shower";

/// The dashboard's plugin, whose page says where its pictures are served from.
fn page() -> Installed {
    let mut plugin = crate::test_support::contracted(PAGE, PAGE, "dashboard.show");
    for placed in &mut plugin.services {
        placed.fields.pictures = Some("/app/public/icons".to_owned());
    }
    plugin
}

/// A machine with [`page`] installed and running, and where its pictures are kept.
fn machine(name: &str) -> (Ctx, PathBuf) {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let ctx = recorded(name, page(), PAGE, Fake::by_path(Vec::new()), runner, true);
    let at = crate::app::project::directory(&ctx)
        .unwrap_or_default()
        .join("mounts/shower/pictures");
    (ctx, at)
}

/// Give [`page`] its pictures on `ctx`: how many were written and taken away, and whether it
/// is owed a start; nothing where that was refused.
fn giving(ctx: &Ctx) -> Option<(usize, usize, bool)> {
    match given(ctx, &[page()], None, &|_| true).as_deref() {
        Ok(
            [
                Given {
                    service,
                    written,
                    removed,
                    owed,
                },
            ],
        ) if service == PAGE => Some((*written, *removed, *owed)),
        _ => None,
    }
}

/// Every name in the directory `at`, sorted.
fn names(at: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(at)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// How many pictures this build carries.
const CARRIED: usize = lemonfiber_bundled::PICTURES.len();

#[test]
fn a_dashboard_is_given_every_picture_this_build_carries_and_is_owed_a_start_until_it_had_one() {
    let (ctx, at) = machine("pictures-given");

    assert_eq!(giving(&ctx), Some((CARRIED, 0, true)));
    for (name, bytes) in lemonfiber_bundled::PICTURES {
        assert!(
            std::fs::read(at.join(name)).is_ok_and(|held| held == *bytes),
            "{name}"
        );
    }
    let journalled = crate::app::targets::layout(&ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .is_some_and(|journal| {
            journal.changes().iter().any(|change| {
                matches!(&change.kind, Kind::Made { path } if *path == at.display().to_string())
            })
        });
    assert!(journalled);

    assert_eq!(giving(&ctx), Some((0, 0, true)));
    taken_up(&ctx, PAGE);
    assert_eq!(giving(&ctx), Some((0, 0, false)));
}

#[test]
fn only_a_picture_that_differs_is_written_and_only_a_file_that_is_none_is_taken_away() {
    let (ctx, at) = machine("pictures-changed");
    let _ = giving(&ctx);
    taken_up(&ctx, PAGE);
    let _ = std::fs::write(at.join("generic.png"), "older");
    let _ = std::fs::write(at.join("retired.png"), "older");
    let _ = std::fs::create_dir_all(at.join("kept"));

    assert_eq!(giving(&ctx), Some((1, 1, true)));
    assert!(!at.join("retired.png").exists());
    assert!(at.join("kept").is_dir());
    assert!(std::fs::read(at.join("generic.png")).is_ok_and(|held| held != b"older"));
}

#[test]
fn what_the_pictures_are_shipped_under_stays_in_the_stack_and_is_never_given_to_a_page() {
    let (ctx, at) = machine("pictures-notices");
    let stack = crate::app::project::directory(&ctx).unwrap_or_default();
    let written = crate::stack::Source::Embedded(&crate::stack::BUNDLED).materialise(Some(&stack));
    assert!(written.is_ok());
    let notices = stack.join("pictures");
    let before = names(&notices);
    assert_eq!(before, ["icons.toml", "licences"]);

    let _ = giving(&ctx);
    let _ = std::fs::write(at.join("retired.png"), "older");
    assert_eq!(giving(&ctx), Some((0, 1, true)));
    cleared(&ctx, &page());
    let _ = giving(&ctx);

    assert_eq!(names(&notices), before);
    assert!(!names(&notices.join("licences")).is_empty());
    assert_eq!(names(&at).len(), CARRIED);
    assert!(
        names(&at)
            .iter()
            .all(|name| lemonfiber_manifest::container::is_picture(name))
    );
}

#[test]
fn a_rehearsal_says_what_it_would_give_and_writes_nothing() {
    let (mut ctx, at) = machine("pictures-rehearsed");
    ctx.dry_run = true;

    assert_eq!(giving(&ctx), Some((CARRIED, 0, true)));
    assert!(!at.exists());
}

#[test]
fn a_page_showing_no_pictures_or_not_reached_or_with_no_stack_to_keep_them_in_is_given_none() {
    let (ctx, at) = machine("pictures-unasked");
    let plain = crate::test_support::contracted(PAGE, PAGE, "dashboard.show");
    assert_eq!(
        given(&ctx, &[plain], None, &|_| true).ok(),
        Some(Vec::new())
    );
    assert_eq!(
        given(&ctx, &[page()], None, &|_| false).ok(),
        Some(Vec::new())
    );
    assert!(!at.exists());

    let mut nowhere = ctx;
    nowhere.settings.stack_dir = None;
    assert_eq!(
        given(&nowhere, &[page()], None, &|_| true).ok(),
        Some(Vec::new())
    );
    cleared(&nowhere, &page());
    taken_up(&nowhere, PAGE);
    assert!(!at.exists());
}

#[test]
fn a_directory_that_cannot_be_read_as_one_is_refused_naming_it() {
    let (ctx, at) = machine("pictures-blocked");
    let _ = std::fs::create_dir_all(at.parent().unwrap_or(&at));
    let _ = std::fs::write(&at, "a file");

    let refused = given(&ctx, &[page()], None, &|_| true).err();

    assert!(refused.is_some_and(|problem| problem.summary.contains(&at.display().to_string())));
}

#[cfg(unix)]
#[test]
fn pictures_are_never_written_through_a_link() {
    let (ctx, at) = machine("pictures-linked");
    let elsewhere = at.with_file_name("elsewhere");
    let _ = std::fs::create_dir_all(&elsewhere);
    assert!(std::os::unix::fs::symlink(&elsewhere, &at).is_ok());

    assert_eq!(giving(&ctx), None);
    cleared(&ctx, &page());

    assert!(names(&elsewhere).is_empty());
}

#[test]
fn a_picture_a_plugin_ships_for_its_service_is_given_under_a_name_of_its_own_while_installed() {
    let (ctx, at) = machine("pictures-own");
    let kept = crate::app::plugins::kept::root(&ctx, PAGE)
        .unwrap_or_default()
        .join("pictures");
    let _ = std::fs::create_dir_all(&kept);
    let picture = lemonfiber_bundled::PICTURES
        .first()
        .map(|(_, bytes)| *bytes)
        .unwrap_or_default();
    let _ = std::fs::write(kept.join("shower.png"), picture);

    assert_eq!(giving(&ctx), Some((CARRIED + 1, 0, true)));
    assert!(std::fs::read(at.join("shower.own.png")).is_ok_and(|held| held == picture));

    let _ = std::fs::write(kept.join("shower.png"), "no picture");
    assert_eq!(giving(&ctx), Some((0, 1, true)));
    assert_eq!(
        set(&ctx, Some(&page())).map(|set| set.len()).ok(),
        Some(CARRIED)
    );
}

#[test]
fn a_dashboard_going_takes_its_pictures_with_it() {
    let (ctx, at) = machine("pictures-cleared");
    let _ = giving(&ctx);
    let mut going = page();
    going
        .services
        .extend(crate::test_support::contracted("other", "other", "dashboard.show").services);

    cleared(&ctx, &going);

    assert!(names(&at).is_empty());
    assert_eq!(names(at.parent().unwrap_or(&at)), ["pictures"]);
}

/// The project running the dashboard alone.
const PROJECT: &str = "services:\n  shower:\n    restart: always\n";

/// Start the dashboard on `ctx`; each service a command took away first.
async fn starting(ctx: &Ctx, runner: &Recording) -> Vec<Vec<String>> {
    let scope = [PAGE.to_owned()];
    let started = renewed(ctx, (&[page()], None), &scope, &[], |gone| gone).await;
    assert!(started.is_ok());
    runner.seen()
}

#[tokio::test]
async fn a_start_creates_a_running_dashboard_again_only_where_its_pictures_changed() {
    let (mut ctx, at) = machine("pictures-started");
    let stack = crate::app::project::directory(&ctx).unwrap_or_default();
    let _ = std::fs::write(stack.join(crate::project::FILE), PROJECT);
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = runner.clone();
    let _ = starting(&ctx, &runner).await;
    let labels = std::fs::read_to_string(stack.join(crate::project::LABELS)).unwrap_or_default();
    let digest = labels
        .lines()
        .find_map(|line| line.trim().strip_prefix(ENTRY_LABEL)?.strip_prefix(": "))
        .map(|digest| digest.trim_matches(['\'', '"']).to_owned());
    assert!(digest.is_some(), "{labels}");
    ctx.seams.engine = Arc::new(
        Reporting::holding(&[PAGE], Lifecycle::Running, Health::Healthy).labelled(
            PAGE,
            digest.as_deref(),
            &[],
        ),
    );
    let before = runner.seen().len();

    assert_eq!(starting(&ctx, &runner).await.len(), before);

    let _ = std::fs::write(at.join("generic.png"), "older");
    let seen = starting(&ctx, &runner).await;
    assert_eq!(seen.get(before..), Some(&[vec![PAGE.to_owned()]][..]));
    assert_eq!(giving(&ctx), Some((0, 0, false)));
}

#[tokio::test]
async fn a_service_runs_where_the_engine_says_so_or_cannot_say() {
    let (mut ctx, _) = machine("pictures-running");
    assert!(runs(&ctx, PAGE).await);
    assert!(!runs(&ctx, "another").await);
    ctx.seams.engine = Arc::new(Reporting::holding(&[PAGE], Lifecycle::Exited, Health::None));
    assert!(!runs(&ctx, PAGE).await);
    ctx.seams.engine = Arc::new(Reporting::absent().refusing(&[Question::List]));
    assert!(runs(&ctx, PAGE).await);
}
