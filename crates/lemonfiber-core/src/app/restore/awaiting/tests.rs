use std::sync::Arc;
use std::time::Duration;

use super::{landed, looked, noted, protected, protected_for, puts_back, returned, Restoring};
use crate::app::fixtures::{keeping_apart, FakeArchive};
use crate::app::Ctx;
use crate::backup::run::spared;
use crate::docker::{Service, State};
use crate::platform::Environment;

/// A run that keeps its archives in a layout of its own, whose starts wait `patience` seconds.
fn machine(patience: u64) -> Ctx {
    let ctx = crate::test_support::a_context().build();
    let ctx = ctx.with_patience(Duration::from_secs(patience));
    keeping_apart(ctx, &Arc::new(FakeArchive::roomy()))
}

/// Each of `found`, as a look at the stack finds it.
fn services(found: &[(&str, State)]) -> Vec<Service> {
    found
        .iter()
        .map(|(id, state)| Service {
            id: (*id).to_owned(),
            name: (*id).to_owned(),
            describes: String::new(),
            profile: "media".to_owned(),
            forms: Vec::new(),
            state: *state,
            criticality: lemonfiber_manifest::Criticality::Core,
            depends_on: Vec::new(),
            exit: None,
        })
        .collect()
}

/// `names`, as a restore notes them.
fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

/// A restore of `put_back` in place, the backup made first called `backup`: whether that one is
/// protected.
fn restored(ctx: &Ctx, put_back: &[&str], backup: Option<&str>) -> bool {
    let is_protected = noted(
        ctx,
        &Restoring {
            services: &names(put_back),
            backup,
            is_whole: false,
        },
    );
    landed(ctx, false);
    is_protected.unwrap_or_default()
}

#[test]
fn a_backup_made_first_is_protected_until_what_was_restored_is_healthy() {
    let ctx = machine(0);
    assert_eq!(looked(&ctx, &[], true), None);
    assert!(restored(&ctx, &["sonarr"], Some("first.tar.gz")));
    assert_eq!(protected(&ctx).ok(), Some(names(&["first.tar.gz"])));

    let bad = looked(
        &ctx,
        &services(&[("sonarr", State::Unhealthy), ("radarr", State::Healthy)]),
        false,
    );
    let waiting = bad.map(|bad| (bad.ordinary_again.len(), bad.awaiting.len()));
    assert_eq!(waiting, Some((0, 1)));

    let good = looked(&ctx, &services(&[("sonarr", State::Healthy)]), false);
    let again = good.map(|good| good.ordinary_again).unwrap_or_default();
    assert!(again.iter().all(|path| path.ends_with("first.tar.gz")) && again.len() == 1);
    assert_eq!(protected(&ctx).ok(), Some(Vec::new()));
    assert_eq!(looked(&ctx, &[], false), None);
}

/// The earlier backup holds the last state anybody saw working, so a restore of the same before
/// that is healthy leaves it the protected one; one of something else has its own.
#[test]
fn a_second_restore_before_that_leaves_the_first_backup_the_protected_one() {
    let ctx = machine(0);
    assert!(restored(&ctx, &["sonarr", "radarr"], Some("first.tar.gz")));
    let earlier = protected_for(&ctx, &names(&["sonarr"]));
    assert!(earlier.is_some_and(|path| path.ends_with("first.tar.gz")));
    assert!(!restored(&ctx, &["sonarr"], Some("second.tar.gz")));
    assert!(restored(&ctx, &["lidarr"], Some("third.tar.gz")));
    let kept = protected(&ctx).unwrap_or_default();
    assert_eq!(kept, ["first.tar.gz", "third.tar.gz"]);
    assert_eq!(protected_for(&ctx, &[]), None);
}

/// A service that declares no check counts once it has run for as long as a start waits, and not
/// before.
#[test]
fn a_service_without_a_check_counts_once_it_has_run_for_a_while() {
    let running = services(&[("sonarr", State::Running)]);
    let patient = machine(120);
    assert!(restored(&patient, &["sonarr"], Some("first.tar.gz")));
    let still = looked(&patient, &running, false).map(|one| one.awaiting.len());
    assert_eq!(still, Some(1), "it was seen running for the first time");

    let ctx = machine(0);
    assert!(restored(&ctx, &["sonarr"], Some("first.tar.gz")));
    let done = looked(&ctx, &running, false).map(|one| one.awaiting.len());
    assert_eq!(done, Some(0));
}

/// Nothing the operator runs asks for it, so no start brings it up; only a start tells that.
#[test]
fn a_service_nothing_asks_for_is_not_waited_for_after_a_start() {
    let ctx = machine(0);
    assert!(restored(&ctx, &["kometa"], Some("first.tar.gz")));
    let looked_at = looked(&ctx, &[], false).map(|one| one.awaiting.len());
    assert_eq!(looked_at, Some(1));
    let started = looked(&ctx, &[], true).map(|one| one.awaiting.len());
    assert_eq!(started, Some(0));
}

#[test]
fn a_restore_that_was_turned_back_is_waited_for_no_more_and_an_earlier_one_is() {
    let ctx = machine(0);
    assert!(restored(&ctx, &["sonarr"], Some("first.tar.gz")));
    let services = names(&["lidarr"]);
    let second = Restoring {
        services: &services,
        backup: Some("second.tar.gz"),
        is_whole: false,
    };
    assert_eq!(noted(&ctx, &second).ok(), Some(true));
    returned(&ctx);
    assert_eq!(protected(&ctx).ok(), Some(names(&["first.tar.gz"])));
}

/// The backups made before lemonfiber was removed count again once everything restored has been
/// healthy, or at once where no service's files came back.
#[test]
fn what_was_kept_from_before_a_removal_waits_for_a_restore_of_everything_to_be_healthy() {
    let ctx = machine(0);
    let dir = ctx.archives.as_ref().map(|kept| kept.paths.backups());
    let dir = dir.unwrap_or_default();
    assert!(std::fs::create_dir_all(&dir).is_ok());
    let whole = |services: &[String]| {
        assert!(spared::note(&dir, "old.tar.gz").is_ok());
        let restoring = Restoring {
            services,
            backup: None,
            is_whole: true,
        };
        assert_eq!(noted(&ctx, &restoring).ok(), Some(false));
        landed(&ctx, true);
        spared::spared(&dir).is_ok_and(|spared| spared.is_empty())
    };
    assert!(whole(&[]), "nothing is there to be healthy");
    assert!(!whole(&names(&["sonarr"])));
    let rehearsing = ctx.clone().rehearsing();
    let healthy = services(&[("sonarr", State::Healthy)]);
    assert!(looked(&rehearsing, &healthy, true).is_some());
    assert!(protected(&ctx).is_ok_and(|kept| kept.is_empty()));
    assert!(spared::spared(&dir).is_ok_and(|spared| !spared.is_empty()));
    assert!(looked(&ctx, &healthy, true).is_some());
    assert!(spared::spared(&dir).is_ok_and(|spared| spared.is_empty()));
}

/// A record that cannot be read never lets a backup be pruned.
#[tokio::test]
async fn a_record_that_cannot_be_read_is_never_taken_for_nothing() {
    let names: Vec<String> = (1..=9)
        .map(|day| format!("lemonfiber-full-{day}.tar.gz"))
        .collect();
    let kept: Vec<_> = names
        .iter()
        .zip(1_u64..)
        .map(|(name, day)| (name.as_str(), crate::instant::Instant::from_seconds(day)))
        .collect();
    let vault = Arc::new(FakeArchive::keeping_backups(&kept));
    let ctx = keeping_apart(crate::test_support::a_context().build(), &vault);
    let from = std::path::Path::new("/backups/another.tar.gz");
    let pruned = || async {
        let made = crate::backup::run::first_of(&ctx, &crate::backup::Scope::WholeStack, (from, 0));
        made.await.map(|report| report.pruned.len()).ok()
    };
    assert!(pruned().await.is_some_and(|pruned| pruned > 0));
    let at = ctx.archives.as_ref().map(|kept| kept.paths.awaited());
    let at = at.unwrap_or_default();
    let _ = at.parent().map(std::fs::create_dir_all);
    assert!(std::fs::write(&at, "{").is_ok());
    assert!(protected(&ctx).is_err());
    assert_eq!(looked(&ctx, &[], true), None);
    assert_eq!(pruned().await, Some(0));
}

#[test]
fn the_command_that_puts_a_backup_back_is_quoted_for_the_shell_it_is_typed_in() {
    let path = std::path::Path::new("/a b/one.tar.gz");
    assert_eq!(
        puts_back(Environment::MacOs, path),
        format!(
            "lemonfiber restore {}",
            crate::shell::posix("/a b/one.tar.gz")
        )
    );
    assert_eq!(
        puts_back(Environment::Windows, path),
        format!(
            "lemonfiber restore {}",
            crate::shell::powershell("/a b/one.tar.gz")
        )
    );
}
