use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::hosting::Hosting;

use super::{Job, standing};
use crate::app::Ctx;
use crate::platform::Environment;
use crate::ports::Host;
use crate::ports::hosting::{Held, Manager, Standing};
use crate::test_support::a_context;

/// A job installed under `name` that writes to `output`.
fn writing(name: &str, output: Option<&str>) -> Held {
    Held {
        output: output.map(PathBuf::from),
        ..Hosting::installed(name, Standing::Running)
    }
}

/// A machine whose jobs write beneath `own`, where it says, holding the upkeep that writes to
/// `output`.
fn holding(own: Option<&str>, output: Option<&str>) -> Ctx {
    let manager = Hosting::holding(Manager::Launchd, "upkeep", writing("upkeep", output));
    let mut ctx = a_context().build().with_hosting(manager as Arc<dyn Host>);
    ctx.settings.hosted = own.map(PathBuf::from);
    ctx
}

/// The one job `ctx` reads.
async fn only(ctx: &Ctx) -> Job {
    match standing(ctx).await.as_deref() {
        Ok([one]) => one.clone(),
        other => unreachable!("one job is read: {other:?}"),
    }
}

#[tokio::test]
async fn a_job_is_this_installations_where_it_writes_into_its_directory_however_that_is_written() {
    let own = Some("/nowhere/lemonfiber/hosted");
    for (written, ours) in [
        ("/nowhere/lemonfiber/hosted/upkeep.log", true),
        ("/nowhere/lemonfiber/hosted//upkeep.log", true),
        ("/nowhere/lemonfiber/Hosted/upkeep.log", false),
        ("/nowhere/lemonfiber-rig/hosted/upkeep.log", false),
    ] {
        let job = only(&holding(own, Some(written))).await;
        assert_eq!(job.ours(), ours, "{written}: {job:?}");
    }

    let mut windows = holding(own, Some("/Nowhere/Lemonfiber/hosted/upkeep.log"));
    windows.environment = Environment::Windows;
    assert!(only(&windows).await.ours());
}

/// One that is not this installation's says whose it is, as far as that is known, and what
/// takes it off.
#[tokio::test]
async fn a_job_that_is_not_known_to_be_this_installations_says_why_and_what_takes_it_off() {
    let own = Some("/nowhere/lemonfiber/hosted");
    let theirs = Some("/elsewhere/lemonfiber/hosted/upkeep.log");
    for (own, output, says) in [
        (own, theirs, "in /elsewhere/lemonfiber, not of this one"),
        (None, theirs, "could not confirm where its own is"),
        (own, None, "does not say which installation"),
    ] {
        let why = only(&holding(own, output)).await.elsewhere;
        assert!(
            why.as_ref().is_some_and(|why| why.contains(says)
                && why.ends_with("lemonfiber hosting remove upkeep takes it off")),
            "{says}: {why:?}"
        );
    }
}

/// Only what lemonfiber installs is read as its job, whatever else is named like one.
#[tokio::test]
async fn only_a_name_lemonfiber_installs_under_is_a_job_of_its() {
    let manager = Hosting::with(Manager::Systemd);
    for name in ["boot", "run-tidy", "run-", "notes", "watch-my-house"] {
        manager.hold(name, writing(name, Some("/records/one.log")));
    }
    let mut ctx = a_context()
        .build()
        .with_hosting(Arc::clone(&manager) as Arc<dyn Host>);
    ctx.settings.hosted = Some(PathBuf::from("/records"));

    let read = standing(&ctx).await.unwrap_or_default();
    let named: Vec<(&str, bool)> = read
        .iter()
        .map(|job| (job.name.as_str(), job.starts()))
        .collect();
    assert_eq!(named, [("boot", true), ("run-tidy", true)]);

    manager.hide("it is locked");
    assert!(
        standing(&ctx)
            .await
            .is_err_and(|why| why.contains("it is locked"))
    );
}
