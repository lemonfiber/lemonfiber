//! A restore where the media server of now tells nothing, or where nothing could be written down.

use std::sync::Arc;

use super::unstated::known;
use super::{answered, bea, Household, Machine};
use crate::app::fixtures::{keeping_apart, FakeArchive, CURRENT};
use crate::app::restore::household::{foretold, reading, stands};
use crate::app::restore::{run, Consent, Kept};
use crate::app::staying::removals;
use crate::backup::{Scope, SCHEMA};
use crate::error::codes::restore::{CHOICE_REFUSED, NOT_NAMED};
use crate::instant::Instant;
use crate::model::Choice;
use crate::test_support::media;

/// Where the record of what is installed is on `machine`.
fn installed_at(machine: &Machine) -> std::path::PathBuf {
    let env_file = machine.ctx.settings.env_file.clone().unwrap_or_default();
    env_file.with_file_name(crate::config::paths::PLUGINS)
}

/// A media server that names nobody who administers it tells nobody apart.
#[tokio::test(start_paused = true)]
async fn an_answer_that_names_no_administrator_is_not_taken_for_the_household() {
    let house = Household::new();
    let dirk = || answered(&[media::member("d1d1", "Dirk", true)]);
    let told = vec![dirk(), dirk(), answered(&house.then)];
    let machine = Machine::answering("restored-unruled", told, false);
    assert_eq!(removals::leaving(&machine.ctx, &bea()), None);

    let done = machine.restored().await.household;

    let why = done.household_untold.unwrap_or_default();
    assert!(why.contains("named nobody who administers it"), "{why}");
}

/// A backup of the whole stack on a machine without a media server knows only whom lemonfiber
/// removed, and says so until the accounts are settled.
#[tokio::test(start_paused = true)]
async fn a_whole_backup_on_a_machine_without_a_media_server_says_that_none_is_here() {
    let house = Household::new();
    let mut machine = Machine::answering("restored-bare", vec![answered(&house.then)], false);
    let record = installed_at(&machine);
    let mut vault = FakeArchive::holding(CURRENT, SCHEMA);
    vault.carrying = true;
    vault.installed = std::fs::read_to_string(&record).ok();
    assert!(vault.installed.is_some() && std::fs::remove_file(&record).is_ok());
    machine.ctx = keeping_apart(machine.ctx, &Arc::new(vault));

    let archive = Kept::At(machine.archive.clone());
    let done = run(&machine.ctx, &archive, false, (&Consent::Standing, None)).await;

    assert!(done.is_ok(), "{:?}", done.err());
    let read = reading(&machine.ctx, None);
    let why = read.and_then(|one| one.untold).unwrap_or_default();
    assert!(why.contains("none is installed here"), "{why}");
}

/// Where whom to keep out cannot be written down nothing is restored.
#[tokio::test(start_paused = true)]
async fn a_restore_that_cannot_write_down_whom_to_keep_out_replaces_nothing() {
    let house = Household::new();
    let told = vec![answered(&house.now)];
    let machine = Machine::answering("restored-unwritten", told, false);
    let paths = machine.ctx.archives.as_ref().map(|kept| kept.paths.clone());
    let at = paths
        .map(|paths| paths.household_owed())
        .unwrap_or_default();
    let mut staging = at.file_name().unwrap_or_default().to_os_string();
    staging.push(".writing");
    assert!(std::fs::create_dir_all(at.with_file_name(staging).join("held")).is_ok());

    let archive = Kept::At(machine.archive.clone());
    let done = run(&machine.ctx, &archive, false, (&Consent::Standing, None)).await;

    assert!(done.is_err());
    assert!(!stands(&machine.ctx));
}

/// A second restore over one that is not done with the household takes over who was in it, and asks
/// nobody again: the accounts there are the earlier restore's.
#[tokio::test(start_paused = true)]
async fn a_restore_over_one_not_done_with_the_household_takes_over_who_was_in_it() {
    let house = Household::new();
    let told = vec![
        answered(&house.now),
        answered(&house.now),
        answered(&house.then),
    ];
    let machine = Machine::answering("restored-over", told, false);
    machine.cut_off().await;
    let owed = reading(&machine.ctx, None);
    assert!(owed.is_some_and(|one| one.back.is_empty() && one.kept_out.is_empty()));
    let before = machine.starts().len();
    let stop = crate::stack::compose::Action::Stop(Vec::new());
    let stopped = crate::app::engine::lifecycle(&machine.ctx, &[], &stop).await;
    assert!(stopped.is_ok(), "{stopped:?}");

    let done = machine.restored().await.household;

    assert_eq!(done.household_shut, None);
    assert_eq!(done.kept_out.len(), 2);
    assert_eq!(machine.starts().len(), before + 1);
}

/// What says what is installed not being read, nobody is known to be out.
#[tokio::test(start_paused = true)]
async fn a_record_of_what_is_installed_that_cannot_be_read_keeps_it_shut() {
    let machine = known("restored-unlisted");
    machine.cut_off().await;
    assert!(std::fs::write(installed_at(&machine), "not a record").is_ok());

    let came = machine.next_start().await.unwrap_or_default();

    assert!(came.household_shut.is_some());
    assert!(stands(&machine.ctx));
}

/// Lemonfiber's own account cannot be kept out, and where nobody comes back there is nobody to
/// choose for.
#[tokio::test(start_paused = true)]
async fn lemonfibers_own_account_cannot_be_kept_out_by_name() {
    let machine = known("restored-own-chosen");
    let early = machine.choosing(Choice::KeepOut, "Bea", None).await;
    assert_eq!(early.err(), Some(NOT_NAMED));

    machine.restored().await;

    let own = crate::config::MEDIA_SERVER_ADMIN_USER;
    let refused = machine.choosing(Choice::KeepOut, own, None).await;
    assert_eq!(refused.err(), Some(CHOICE_REFUSED));
}

/// A backup of another project's files brings no accounts back.
#[test]
fn a_backup_of_an_existing_project_foretells_nothing_of_the_household() {
    let machine = known("foretold-existing");
    let scope = Scope::existing("theirs", &[]);
    let told = foretold(&machine.ctx, &scope, None, Instant::from_seconds(1));
    assert_eq!(told, None);
}
