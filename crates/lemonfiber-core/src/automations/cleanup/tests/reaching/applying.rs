//! What applying a plan comes to, file by file, and an apply refused once what it was
//! drawn from no longer reads the same.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use lemonfiber_fixtures::http::Fake;

use super::super::super::store;
use super::{answering_first, asked, drawn, holding, setting, stack};
use crate::app::{CleanupAction, Ctx};
use crate::error::codes::cleanup::{NO_WATCH_DATA, PLAN_CHANGED};
use crate::model::{Cleaned, CleanedFile, CleanupState};
use crate::ports::filesystem::{Beneath, Confined, Fault, Lying, Readable};
use crate::ports::service::{DeletedFile, Deletion, FoundItem};
use crate::test_support::adapted::unavailable;
use crate::test_support::curators;

/// A disk reading the file at `forgotten` only `left` more times, and as absent after.
struct Forgetting {
    inner: Arc<dyn Confined>,
    forgotten: PathBuf,
    left: AtomicUsize,
}

impl Confined for Forgetting {
    fn read(&self, path: &Path, within: &Path) -> Beneath {
        if path.ends_with(&self.forgotten)
            && self
                .left
                .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                    left.checked_sub(1)
                })
                .is_err()
        {
            return Beneath::Absent;
        }
        self.inner.read(path, within)
    }

    fn overwrite(&self, path: &Path, within: &Path, contents: &[u8]) -> Result<(), Fault> {
        self.inner.overwrite(path, within, contents)
    }

    fn written(
        &self,
        path: &Path,
        within: &Path,
        contents: &[u8],
        readable: Readable,
    ) -> Result<(), Fault> {
        self.inner.written(path, within, contents, readable)
    }

    fn lies(&self, path: &Path, within: &Path) -> Lying {
        self.inner.lies(path, within)
    }

    fn moved(&self, from: &Path, to: &Path, within: &Path) -> Result<(), Fault> {
        self.inner.moved(from, to, within)
    }

    fn made(&self, path: &Path, within: &Path, readable: Readable) -> Result<(), Fault> {
        self.inner.made(path, within, readable)
    }

    fn replaced(
        &self,
        path: &Path,
        within: &Path,
        contents: &[u8],
        readable: Readable,
    ) -> Result<(), Fault> {
        self.inner.replaced(path, within, contents, readable)
    }

    fn bytes(&self, path: &Path, within: &Path) -> Result<Option<Vec<u8>>, Fault> {
        self.inner.bytes(path, within)
    }

    fn removed(&self, path: &Path, within: &Path) -> Result<(), Fault> {
        self.inner.removed(path, within)
    }
}

/// Each file the plan drawn on `ctx` came to once applied.
async fn applied(ctx: &Ctx) -> Vec<CleanedFile> {
    let id = drawn(ctx).await;
    asked(ctx, CleanupAction::Apply { id })
        .await
        .ok()
        .and_then(|report| report.applied)
        .map(|applied| applied.files)
        .unwrap_or_default()
}

/// What each file came to, and why where it was kept.
fn came_to(files: &[CleanedFile]) -> Vec<(Cleaned, Option<String>)> {
    files
        .iter()
        .map(|file| (file.came_to, file.why.clone()))
        .collect()
}

#[tokio::test]
async fn a_file_its_curator_deleted_is_removed_and_one_it_said_nothing_of_or_failed_is_kept() {
    for (name, http, came) in [
        (
            "cleanup-removed",
            holding(8_000_000_000, Deletion::Deleted),
            (Cleaned::Removed, ""),
        ),
        (
            "cleanup-unanswered",
            answering_first(
                vec![curators::answering(
                    curators::FILM,
                    "delete_files",
                    &Vec::<DeletedFile>::new(),
                )],
                8_000_000_000,
                Deletion::Deleted,
            ),
            (Cleaned::Kept, "its curator did not say what became of it"),
        ),
        (
            "cleanup-delete-failed",
            answering_first(
                vec![(
                    curators::curating(curators::FILM, "delete_files"),
                    unavailable(),
                )],
                8_000_000_000,
                Deletion::Deleted,
            ),
            (Cleaned::Kept, " is not answering"),
        ),
    ] {
        let (_project, ctx) = stack(name, http, 200);
        let files = came_to(&applied(&ctx).await);
        assert_eq!(
            files.iter().map(|(came, _)| *came).collect::<Vec<_>>(),
            [came.0],
            "{name}"
        );
        assert!(
            files
                .iter()
                .all(|(_, why)| why.as_deref().unwrap_or_default().contains(came.1)),
            "{name}: {files:?}"
        );
    }
}

#[tokio::test]
async fn a_file_that_could_not_be_journalled_first_is_kept_and_its_curator_never_asked() {
    let http = holding(8_000_000_000, Deletion::Deleted);
    let (_project, ctx) = stack("cleanup-unjournalled", Arc::clone(&http), 200);
    if let Some(journal) = crate::app::targets::layout(&ctx).map(|paths| paths.journal()) {
        let _ = std::fs::create_dir_all(journal.join("in-the-way"));
    }
    assert_eq!(
        came_to(&applied(&ctx).await),
        [(
            Cleaned::Kept,
            Some("it could not be journalled first, so it was not deleted".to_owned())
        )]
    );
    assert!(!http.asked_for(curators::curating(curators::FILM, "delete_files")));
}

#[tokio::test]
async fn a_file_whose_curator_could_no_longer_be_asked_once_drawn_is_kept() {
    let http = holding(8_000_000_000, Deletion::Deleted);
    let (_project, ctx) = stack("cleanup-unasked", Arc::clone(&http), 200);
    let id = drawn(&ctx).await;
    let mut forgetting = ctx.clone();
    forgetting.seams.confined = Arc::new(Forgetting {
        inner: Arc::clone(&ctx.seams.confined),
        forgotten: Path::new(curators::FILM.adapter).join(lemonfiber_contract::adapter::KEY_FILE),
        left: AtomicUsize::new(1),
    });

    let files = asked(&forgetting, CleanupAction::Apply { id })
        .await
        .ok()
        .and_then(|report| report.applied)
        .map(|applied| applied.files)
        .unwrap_or_default();
    assert_eq!(
        came_to(&files),
        [(
            Cleaned::Kept,
            Some("its curator could not be asked".to_owned())
        )]
    );
    assert!(!http.asked_for(curators::curating(curators::FILM, "delete_files")));
}

#[tokio::test]
async fn an_apply_once_the_watch_record_cannot_be_read_is_refused_and_cleanup_says_why() {
    let (_project, ctx) = stack(
        "cleanup-apply-unread",
        holding(8_000_000_000, Deletion::Deleted),
        200,
    );
    let id = drawn(&ctx).await;
    setting(&ctx, crate::settings::own::MEMBER_HISTORY, "off");

    assert_eq!(
        asked(&ctx, CleanupAction::Apply { id }).await.err(),
        Some(NO_WATCH_DATA)
    );
    let shown = asked(&ctx, CleanupAction::Show).await;
    assert_eq!(
        shown.map(|report| (report.state, report.refused.is_some())),
        Ok((CleanupState::Degraded, true))
    );
}

#[tokio::test]
async fn an_apply_once_nothing_matches_is_refused_saying_so() {
    let (_project, ctx) = stack(
        "cleanup-apply-emptied",
        holding(8_000_000_000, Deletion::Deleted),
        200,
    );
    let id = drawn(&ctx).await;
    let emptied: Arc<Fake> = answering_first(
        vec![curators::answering(
            curators::FILM,
            "library",
            &Vec::<FoundItem>::new(),
        )],
        8_000_000_000,
        Deletion::Deleted,
    );
    let ctx = ctx.with_http(emptied);

    let refused = super::super::super::answered(&ctx, CleanupAction::Apply { id }).await;
    let detail = refused.err().map(|problem| (problem.code, problem.detail));
    assert_eq!(detail.as_ref().map(|(code, _)| *code), Some(PLAN_CHANGED));
    assert!(detail
        .and_then(|(_, said)| said)
        .is_some_and(|said| said.contains("nothing matches now")));
}

#[tokio::test]
async fn a_plan_being_applied_says_cleanup_is_cleaning() {
    let (_project, ctx) = stack(
        "cleanup-cleaning",
        holding(8_000_000_000, Deletion::Deleted),
        200,
    );
    let mut kept = store::kept(&ctx).unwrap_or_default();
    kept.applying = true;
    assert!(store::keep(&ctx, &kept).is_ok());
    assert_eq!(
        asked(&ctx, CleanupAction::Show)
            .await
            .map(|report| report.state),
        Ok(CleanupState::Cleaning)
    );
}

#[tokio::test]
async fn space_running_short_on_a_machine_running_no_cleanup_draws_nothing() {
    let ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            data_root: Some(PathBuf::from("/srv/media")),
            ..crate::config::Settings::default()
        })
        .build()
        .with_filesystem(Arc::new(
            crate::test_support::SeedFs::keyed(None).with_facts(
                crate::ports::filesystem::StorageFacts {
                    point: PathBuf::from("/srv"),
                    kind: crate::ports::filesystem::FsKind::classify("ext4"),
                    removable: false,
                    available: 1_000_000_000,
                    total: 1_000_000_000_000,
                },
            ),
        ))
        .with_occupancy(lemonfiber_fixtures::walking::Walking::holding(Vec::new()));
    assert!(crate::space::run::critical(&ctx).await);

    super::super::super::pressed(&ctx).await;
    assert!(crate::app::outbox::load(&ctx).history().is_empty());
}
