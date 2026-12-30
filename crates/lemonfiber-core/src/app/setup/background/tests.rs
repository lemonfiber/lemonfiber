use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemonfiber_fixtures::hosting::Hosting as Fake;
use lemonfiber_fixtures::scratch::Scratch;

use super::{settled, UNWATCHED};
use crate::app::Ctx;
use crate::autostart::DECLINE_CONSEQUENCE;
use crate::config::Settings;
use crate::model::{BackgroundJob, Hosting};
use crate::ports::hosting::{Held, Manager, Standing};
use crate::ports::Host;
use crate::test_support::Holds as _;
use crate::wizard::Answers;

/// A machine set up beneath a scratch directory whose service manager is `manager`.
fn machine(named: &str, manager: &Arc<Fake>) -> Ctx {
    let dir = Scratch::new(named);
    assert!(std::fs::write(dir.join(".env"), "").is_ok());
    crate::test_support::a_context()
        .settings(Settings {
            env_file: Some(dir.join(".env")),
            program: Some(PathBuf::from("/usr/local/bin/lemonfiber")),
            hosted: Some(PathBuf::from("/records")),
            ..Settings::default()
        })
        .build()
        .with_hosting(Arc::clone(manager) as Arc<dyn Host>)
        .holding(dir)
}

/// Setup answered with `boot` and `watch`.
fn answered(boot: bool, watch: bool) -> Answers {
    Answers {
        autostart: Some(boot),
        watch: Some(watch),
        ..Answers::default()
    }
}

/// Each name `manager` was handed.
fn placed(manager: &Fake) -> Vec<String> {
    manager.placed().into_iter().map(|one| one.name).collect()
}

/// Each job's name and how it stands.
fn stands(jobs: &[BackgroundJob]) -> Vec<(&str, Hosting)> {
    jobs.iter()
        .map(|job| (job.name.as_str(), job.standing))
        .collect()
}

#[tokio::test]
async fn a_yes_installs_that_job_and_no_other() {
    for (boot, watch, installed) in [
        (true, false, vec!["boot"]),
        (false, true, vec!["watch"]),
        (true, true, vec!["boot", "watch"]),
        (false, false, Vec::new()),
    ] {
        let manager = Fake::with(Manager::Systemd);
        let ctx = machine("background-yes", &manager);

        let jobs = settled(&ctx, &answered(boot, watch)).await;

        assert_eq!(placed(&manager), installed);
        for job in &jobs {
            let there = installed.contains(&job.name.as_str());
            assert_eq!(job.standing.installed(), there, "{job:?}");
            assert_eq!((job.wanted, job.lacking.is_none()), (there, there));
            assert_eq!(job.why, None);
        }
    }
}

#[tokio::test]
async fn a_no_says_what_does_not_happen_and_what_installs_it() {
    let manager = Fake::with(Manager::Systemd);
    let ctx = machine("background-no", &manager);

    let jobs = settled(&ctx, &Answers::default()).await;

    let said: Vec<(Option<&str>, &str)> = jobs
        .iter()
        .map(|job| (job.lacking.as_deref(), job.command.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            (Some(DECLINE_CONSEQUENCE), "lemonfiber hosting install boot"),
            (Some(UNWATCHED), "lemonfiber hosting install watch"),
        ]
    );
}

#[tokio::test]
async fn a_job_the_machine_refuses_is_said_with_why() {
    let manager = Fake::refusing(Manager::Systemd, "Failed to connect to bus");
    let ctx = machine("background-refused", &manager);

    let jobs = settled(&ctx, &answered(true, true)).await;

    for job in &jobs {
        assert!(!job.standing.installed(), "{job:?}");
        assert!(job.wanted && job.lacking.is_some());
        assert!(job
            .why
            .as_ref()
            .is_some_and(|why| why.contains("Failed to connect to bus")));
    }
}

#[tokio::test]
async fn a_machine_with_no_service_manager_refuses_a_yes_and_takes_a_no() {
    let ctx = machine("background-unsupported", &Fake::unsupported());

    let jobs = settled(&ctx, &answered(true, false)).await;

    assert_eq!(
        stands(&jobs),
        [
            ("boot", Hosting::Unsupported),
            ("watch", Hosting::Unsupported)
        ]
    );
    let why: Vec<bool> = jobs.iter().map(|job| job.why.is_some()).collect();
    assert_eq!(why, [true, false]);
}

/// The guard, installed by the installation whose jobs write beneath `records`.
fn guard_of(records: &Path) -> Held {
    Held {
        output: Some(records.join("watch.log")),
        ..Fake::installed("watch", Standing::Running)
    }
}

#[tokio::test]
async fn a_no_takes_off_the_job_that_stands_here_and_leaves_one_of_another_installation() {
    for (records, taken) in [("/records", true), ("/elsewhere/records", false)] {
        let manager = Fake::holding(Manager::Systemd, "watch", guard_of(Path::new(records)));
        let ctx = machine("background-off", &manager);

        let jobs = settled(&ctx, &answered(false, false)).await;

        let withdrawn = manager.withdrawn();
        assert_eq!(withdrawn.contains(&"watch".to_owned()), taken, "{records}");
        assert_eq!(
            jobs.last()
                .map(|job| (job.standing.installed(), job.why.is_some())),
            Some((!taken, !taken))
        );
    }
}

#[tokio::test]
async fn a_job_that_cannot_be_taken_off_or_looked_for_is_said_with_why() {
    let stuck = Fake::holding(Manager::Systemd, "watch", guard_of(Path::new("/records")));
    stuck.keep_hold("watch", "it is busy");
    let hidden = Fake::with(Manager::Systemd);
    hidden.hide("the folder cannot be read");
    for (manager, says) in [(stuck, "it is busy"), (hidden, "the folder cannot be read")] {
        let ctx = machine("background-stuck", &manager);

        let jobs = settled(&ctx, &answered(false, false)).await;

        assert!(
            jobs.last()
                .and_then(|job| job.why.as_ref())
                .is_some_and(|why| why.contains(says)),
            "{says}: {jobs:?}"
        );
    }
}

#[tokio::test]
async fn a_rehearsal_says_what_was_asked_and_hands_the_machine_nothing() {
    let manager = Fake::holding(Manager::Systemd, "watch", guard_of(Path::new("/records")));
    let ctx = machine("background-rehearsed", &manager).rehearsing();

    let jobs = settled(&ctx, &answered(true, false)).await;

    assert_eq!(
        stands(&jobs),
        [("boot", Hosting::NotHosted), ("watch", Hosting::Hosted)]
    );
    let wanted: Vec<bool> = jobs.iter().map(|job| job.wanted).collect();
    assert_eq!(wanted, [true, false]);
    assert!(placed(&manager).is_empty() && manager.withdrawn().is_empty());
}

/// The start at boot runs as soon as it is placed, so the restart this machine is in counts
/// as dealt with before: setup starts nothing it did not say.
#[tokio::test]
async fn the_start_at_boot_starts_nothing_when_it_is_placed() {
    let manager = Fake::with(Manager::Systemd);
    let started = lemonfiber_fixtures::machine::Booted {
        at: Some(1_000),
        power: None,
    };
    let ctx = machine("background-at-once", &manager)
        .with_started(Arc::new(started) as Arc<dyn crate::ports::machine::Started>);
    let mut returning = crate::autostart::Returning::default().answering(true);
    returning.started(&["library".to_owned()]);
    crate::autostart::run::save(&ctx, &returning);

    let _ = settled(&ctx, &answered(true, false)).await;
    let ran = crate::app::boot::at_boot(&ctx).await;

    assert!(
        ran.as_ref().is_ok_and(|one| one
            .held
            .as_deref()
            .is_some_and(|said| said.contains("has not restarted since"))),
        "{ran:?}"
    );
}

/// A yes on a machine whose jobs cannot be looked for places nothing, and says why.
#[tokio::test]
async fn a_yes_that_cannot_look_whose_job_stands_there_places_nothing() {
    let hidden = Fake::with(Manager::Systemd);
    hidden.hide("the folder cannot be read");
    let ctx = machine("background-hidden", &hidden);

    let jobs = settled(&ctx, &answered(true, true)).await;

    assert!(placed(&hidden).is_empty());
    assert!(jobs.iter().all(|job| job
        .why
        .as_ref()
        .is_some_and(|why| why.contains("the folder cannot be read"))));
}

/// A yes leaves the job of another installation as it is and says whose it is, as a no does.
#[tokio::test]
async fn a_yes_replaces_only_a_job_of_this_installation() {
    for (records, replaced) in [("/records", true), ("/elsewhere/records", false)] {
        let manager = Fake::holding(Manager::Systemd, "watch", guard_of(Path::new(records)));
        let ctx = machine("background-whose", &manager);

        let jobs = settled(&ctx, &answered(false, true)).await;

        assert_eq!(
            placed(&manager).contains(&"watch".to_owned()),
            replaced,
            "{records}"
        );
        let why = jobs.last().and_then(|job| job.why.as_deref());
        assert_eq!(
            why.is_some_and(|why| why.contains("/elsewhere, not of this one")),
            !replaced,
            "{why:?}"
        );
    }
}
