use std::sync::Arc;

use super::{held_apart, one, readied, steps, whole};
use crate::app::Ctx;
use crate::config::Settings;
use crate::migration::version::Jump;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::filesystem::Presence;
use crate::stack::compose::Action;
use crate::test_support::{a_context, spoke, Holds as _, Reporting};
use crate::update::{Change, Ending};
use lemonfiber_fixtures::mounted::Mounts;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::Recording;

/// A change moving `service` a minor step.
fn change(service: &str) -> Change {
    Change {
        service: service.to_owned(),
        current: "1.0.0".to_owned(),
        target: "1.1.0".to_owned(),
        jump: Jump::Minor,
        irreversible: false,
        refused: false,
        because: String::new(),
    }
}

#[test]
fn a_change_to_a_held_service_is_set_apart_and_every_other_kept_in_order() {
    let (held, taken) = held_apart(
        vec![change("sonarr"), change("gluetun"), change("radarr")],
        |service| service == "gluetun",
    );
    assert_eq!(held, vec!["gluetun".to_owned()]);
    let kept: Vec<String> = taken.into_iter().map(|one| one.service).collect();
    assert_eq!(kept, vec!["sonarr".to_owned(), "radarr".to_owned()]);
}

#[test]
fn every_change_held_leaves_no_step_and_never_an_empty_list_to_name() {
    let (held, taken) = held_apart(vec![change("gluetun")], |_| true);
    assert_eq!(held, vec!["gluetun".to_owned()]);
    assert!(taken.is_empty());
}

/// A machine with its library on a drive that goes, leaving its folder, once `docker` is told
/// to `start`.
fn machine(name: &str, start: &str) -> (Ctx, Arc<Mounts>, Arc<Recording>) {
    let dir = Scratch::new(name);
    let mounts = Arc::new(Mounts::default()).mounted("/Volumes/Media", Presence::On(9));
    let goes = Arc::clone(&mounts);
    let hook = move || goes.unmounted("/Volumes/Media");
    let runner = Arc::new(Recording::answering(Ok(spoke(""))).on(start, hook));
    let engine = Reporting::holding(&["sonarr"], Lifecycle::Running, Health::Healthy)
        .mounting(&[("/Volumes/Media", "/data")]);
    let ctx = a_context()
        .runner(runner.clone())
        .engine(Arc::new(engine))
        .settings(Settings {
            env_file: Some(dir.join(".env")),
            stack_dir: Some(dir.join("stack")),
            data_root: Some("/Volumes/Media".into()),
            ..Settings::default()
        })
        .build()
        .with_volume(mounts.clone())
        .holding(dir);
    (ctx, mounts, runner)
}

/// Whether `runner` was told to start anything.
fn started(runner: &Recording) -> bool {
    runner.ran("up")
}

/// A drive that goes during the backup, after the update asked for it once, has the service that
/// is to move left as it is; one that goes while the service starts has it stopped.
#[tokio::test(start_paused = true)]
async fn a_service_is_moved_only_over_a_drive_that_is_there_at_its_own_start() {
    for (name, before) in [("update-away", true), ("update-went", false)] {
        let (ctx, mounts, runner) = machine(name, "up");
        let manifest = ctx.stack.manifest().ok();
        let taken = steps(&ctx, vec![change("sonarr")]).await.ok();
        let (Some(manifest), Some([step])) = (manifest, taken.as_deref()) else {
            unreachable!("the stack holds sonarr");
        };
        crate::app::engine::grounded::mounted::kept(&ctx).await;
        if before {
            mounts.unmounted("/Volumes/Media");
            assert!(readied(&ctx, step, &["sonarr".to_owned()]).await.is_err());
        }

        let (ending, why) = one(&ctx, &manifest, step).await;

        assert_ne!(ending, Ending::Updated, "{name}");
        assert!(
            why.is_some_and(|why| why.contains("/Volumes/Media")),
            "{name}"
        );
        assert_eq!(started(&runner), !before, "{name}");
        let stopped = runner
            .seen()
            .iter()
            .any(|argv| argv.join(" ") == "docker stop id-sonarr");
        assert_eq!(stopped, !before, "{name}");
    }
}

/// The stack is put back as it was only over a drive that is there, and not said to be where
/// the drive went meanwhile.
#[tokio::test(start_paused = true)]
async fn the_stack_is_put_back_only_over_a_drive_that_stays() {
    for (name, before) in [("putting-back-away", true), ("putting-back-went", false)] {
        let (ctx, mounts, runner) = machine(name, "up");
        crate::app::engine::grounded::mounted::kept(&ctx).await;
        if before {
            mounts.unmounted("/Volumes/Media");
        }

        let start = Action::Start(vec!["sonarr".to_owned()]);
        let refused = Box::pin(whole(&ctx, &start)).await.err();

        assert!(
            refused.is_some_and(|one| one.summary.contains("/Volumes/Media")),
            "{name}"
        );
        assert_eq!(started(&runner), !before, "{name}");
    }
}
