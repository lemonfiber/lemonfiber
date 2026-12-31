//! An export whose lines the core reads itself, narrowed as the viewer narrows them and
//! written beneath the stack's directory.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::ports::Chance;
use lemonfiber_fixtures::remembering::Remembering;
use lemonfiber_fixtures::stack::LIBRARY;

use super::Exported;
use crate::app::fixtures::FakeArchive;
use crate::app::surfacing::Answer;
use crate::app::{dispatch, Command, Ctx, Exporting, Outcome, Selecting, Surfacing};
use crate::archive::Archiving;
use crate::config::paths::Paths;
use crate::error::codes::bundle::NOWHERE_TO_KEEP;
use crate::logs::Level;
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::{a_context, Reporting};

/// Where the stack keeps its files in these tests.
const STACK: &str = "/srv/lemonfiber";

/// A run whose engine holds the library form, with jellyfin and seerr saying a line each
/// of two severities, its files kept beneath [`STACK`] where `kept`.
fn saying(kept: bool) -> (Ctx, Arc<Remembering>) {
    let engine = Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy)
        .saying_at(
            "jellyfin",
            "2026-08-21T19:00:01.000000000Z",
            "level=error disk full",
        )
        .saying_at(
            "jellyfin",
            "2026-08-21T19:00:02.000000000Z",
            "level=info DISK fine",
        )
        .saying_at(
            "seerr",
            "2026-08-21T19:00:03.000000000Z",
            "level=error token gone",
        );
    let files = Arc::new(Remembering::default());
    let ctx = a_context()
        .engine(Arc::new(engine))
        .build()
        .with_random(Arc::new(Chance::repeating(vec![7])))
        .with_filesystem(Arc::clone(&files) as Arc<_>);
    let ctx = if kept {
        ctx.with_archives(Archiving {
            paths: Paths::at(Path::new(STACK), Path::new(STACK)),
            vault: Arc::new(FakeArchive::roomy()),
        })
    } else {
        ctx
    };
    (ctx, files)
}

/// Errors and worse that mention a disk, from the library form's latest lines.
fn errors_about_a_disk() -> Command {
    Command::Surface(Surfacing::Export(Exporting::Selected(Selecting {
        forms: vec!["library".to_owned()],
        services: Vec::new(),
        tail: 20,
        least: Some(Level::Error),
        text: Some("Disk".to_owned()),
    })))
}

/// Where an export asked for at `ctx`'s moment is written.
fn kept_at(ctx: &Ctx) -> PathBuf {
    Path::new(STACK)
        .join("exports")
        .join(format!("lemonfiber-logs-{}.txt", ctx.seconds()))
}

/// An export of `lines`, after what it says of itself.
fn headed(lines: &str) -> String {
    format!("{}\n\n{lines}", crate::app::exporting::UNREPLACED)
}

#[tokio::test]
async fn the_lines_a_selection_reads_are_narrowed_and_written_beneath_the_stack() {
    let (ctx, files) = saying(true);

    let answered = dispatch(errors_about_a_disk(), &ctx).await;

    let path = kept_at(&ctx);
    assert_eq!(
        answered.ok(),
        Some(Outcome::Surfaced(Answer::Exported(Exported {
            path: path.display().to_string(),
            rehearsed: false,
            unreplaced: crate::app::exporting::UNREPLACED.to_owned(),
        })))
    );
    assert_eq!(
        files.at(&path),
        Some(headed("jellyfin | level=error disk full\n"))
    );
}

#[tokio::test]
async fn a_selection_with_nothing_narrowed_keeps_every_line_it_reads() {
    let (ctx, files) = saying(true);
    let everything = Command::Surface(Surfacing::Export(Exporting::Selected(Selecting {
        forms: Vec::new(),
        services: vec!["jellyfin".to_owned()],
        tail: 20,
        least: None,
        text: None,
    })));

    assert!(dispatch(everything, &ctx).await.is_ok());

    assert_eq!(
        files.at(&kept_at(&ctx)),
        Some(headed(
            "jellyfin | level=error disk full\njellyfin | level=info DISK fine\n"
        ))
    );
}

#[tokio::test]
async fn a_rehearsed_selection_says_where_it_would_go_and_writes_nothing() {
    let (ctx, files) = saying(true);
    let ctx = ctx.rehearsing();

    let answered = dispatch(errors_about_a_disk(), &ctx).await;

    let path = kept_at(&ctx);
    assert_eq!(
        answered.ok(),
        Some(Outcome::Surfaced(Answer::Exported(Exported {
            path: path.display().to_string(),
            rehearsed: true,
            unreplaced: crate::app::exporting::UNREPLACED.to_owned(),
        })))
    );
    assert_eq!(files.at(&path), None);
}

#[tokio::test]
async fn a_run_that_cannot_say_where_the_stack_is_writes_no_selection() {
    let (ctx, _) = saying(false);

    let refused = dispatch(errors_about_a_disk(), &ctx).await.err();

    assert_eq!(refused.map(|problem| problem.code), Some(NOWHERE_TO_KEEP));
}

#[test]
fn every_severity_is_named_by_the_word_a_surface_shows_and_nothing_else() {
    for level in Level::ALL {
        assert_eq!(Level::named(level.word()), Some(level));
    }
    assert_eq!(Level::named("ERROR"), None);
    assert_eq!(Level::named("err"), None);
}

#[tokio::test]
async fn a_selection_is_written_without_the_secret_of_an_invitation() {
    let engine = Reporting::holding(&LIBRARY, Lifecycle::Running, Health::Healthy).saying_at(
        "jellyfin",
        "2026-08-21T19:00:01.000000000Z",
        "GET /invitation/Ab-c_9dE-f_3Gh-i_4Jk 200",
    );
    let (mut ctx, files) = saying(true);
    ctx.seams.engine = Arc::new(engine);
    let everything = Command::Surface(Surfacing::Export(Exporting::Selected(Selecting {
        forms: Vec::new(),
        services: vec!["jellyfin".to_owned()],
        tail: 20,
        least: None,
        text: None,
    })));

    assert!(dispatch(everything, &ctx).await.is_ok());

    let written = files.at(&kept_at(&ctx)).unwrap_or_default();
    assert!(!written.contains("Ab-c_9dE-f_3Gh-i_4Jk"), "{written}");
    assert!(
        written.contains("jellyfin | GET /invitation/("),
        "{written}"
    );
}
