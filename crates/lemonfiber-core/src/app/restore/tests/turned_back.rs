//! What a restore that replaced nothing answers.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use super::{a_stopped_run, restoring};
use crate::app::fixtures::{keeping_apart, FakeArchive, CURRENT};
use crate::archive::Fault;
use crate::backup::SCHEMA;
use crate::error::codes::config::CONFIG_NOT_WRITTEN;
use crate::error::codes::restore::STILL_RUNNING;

/// A copy that could not be written on this machine is no fault of the archive's.
#[tokio::test]
async fn a_copy_this_machine_cannot_write_is_not_called_a_corrupt_backup() {
    let mut vault = FakeArchive::holding(CURRENT, SCHEMA);
    vault.extract = Err(Fault::new("the disk is full").while_writing());

    let refused = restoring(&Arc::new(vault)).await.err();

    let code = refused.map(|problem| problem.code);
    assert_eq!(code, Some(CONFIG_NOT_WRITTEN));
}

/// A service's files that were not unpacked since something may write where they go are no fault of
/// Docker's: what to stop is said.
#[test]
fn files_that_were_not_unpacked_over_a_running_service_name_what_to_stop() {
    let why = crate::held::Refused::Written {
        at: "/srv/config/sonarr".into(),
        by: "lemonfiber-sonarr-1".to_owned(),
    };

    let refused = super::super::refusals::unreturned("sonarr", &why);

    assert_eq!(refused.code, STILL_RUNNING);
    assert!(
        refused
            .detail
            .as_deref()
            .is_some_and(|said| said.contains("lemonfiber-sonarr-1")),
        "{refused:?}"
    );
}

/// Whether anything was replaced or not, what refused the restore is what is answered.
#[tokio::test]
async fn a_restore_turned_back_answers_what_refused_it() {
    let ctx = a_stopped_run(&Arc::new(FakeArchive::roomy()));
    let corrupt = || super::super::refusals::corrupt(&Fault::new("cut short"));
    for overwrote in [true, false] {
        let refused = super::super::refused::Refused {
            problem: Box::new(corrupt()),
            overwrote,
        };
        let copy = super::super::copy::Copy::default();
        let nothing_lay = (Path::new("/nowhere"), &BTreeSet::new());

        let said = super::super::landing::turned_back(&ctx, &copy, nothing_lay, refused).await;

        assert_eq!(*said, corrupt(), "{overwrote}");
    }
}

/// Any other command puts back what an update that was cut off kept, over what the restore
/// replaced, so where that is and what goes on is said, and only where something was replaced.
#[tokio::test]
async fn a_restore_that_replaced_something_says_what_a_cut_off_update_still_keeps() {
    let vault = Arc::new(FakeArchive::roomy());
    let mut ctx = keeping_apart(crate::test_support::a_context().build(), &vault);
    if let Some(archives) = &ctx.archives {
        ctx.settings.env_file = Some(archives.paths.env_file());
        ctx.settings.stack_dir = Some(archives.paths.stack());
    }
    let Some(layout) = crate::app::targets::layout(&ctx) else {
        unreachable!("the run says where its files are")
    };
    let kept = layout.earlier().join("komga.coming");
    assert!(std::fs::create_dir_all(&kept).is_ok());
    let said = |overwrote| {
        let refused = super::super::refused::Refused {
            problem: Box::new(super::super::refusals::corrupt(&Fault::new("cut short"))),
            overwrote,
        };
        let (ctx, copy) = (&ctx, super::super::copy::Copy::default());
        async move {
            let nothing_lay = (Path::new("/nowhere"), &BTreeSet::new());
            super::super::landing::turned_back(ctx, &copy, nothing_lay, refused)
                .await
                .meaning
        }
    };

    let replaced = said(true).await;
    let at = kept.display().to_string();
    for part in ["an update of komga", at.as_str(), "restore again before"] {
        assert!(replaced.contains(part), "{part}: {replaced}");
    }
    let untouched = said(false).await;
    assert!(!untouched.contains("komga"), "{untouched}");
}
