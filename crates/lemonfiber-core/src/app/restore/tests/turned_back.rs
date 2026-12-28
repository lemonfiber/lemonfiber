//! What a restore that replaced nothing answers.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use super::{a_stopped_run, restoring};
use crate::app::fixtures::{FakeArchive, CURRENT};
use crate::archive::Fault;
use crate::backup::SCHEMA;
use crate::error::codes::config::CONFIG_NOT_WRITTEN;

/// A copy that could not be written on this machine is no fault of the archive's.
#[tokio::test]
async fn a_copy_this_machine_cannot_write_is_not_called_a_corrupt_backup() {
    let mut vault = FakeArchive::holding(CURRENT, SCHEMA);
    vault.extract = Err(Fault::new("the disk is full").while_writing());

    let refused = restoring(&Arc::new(vault)).await.err();

    let code = refused.map(|problem| problem.code);
    assert_eq!(code, Some(CONFIG_NOT_WRITTEN));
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
