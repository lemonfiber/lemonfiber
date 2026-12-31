use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::{grounded, once, over as over_the, over_a_plugin, waited, NO_DATA_LOCATION};
use crate::app::Ctx;
use crate::config::Settings;
use crate::ports::docker::{Origin, Target};
use crate::ports::filesystem::Presence;
use crate::stack::compose::Action;
use crate::test_support::{a_context, a_placed, an_installed};
use lemonfiber_fixtures::mounted::Drive;
use lemonfiber_fixtures::scratch::Scratch;

/// A context whose data location answers with the given readings in turn.
fn ctx_reading(readings: Vec<Presence>) -> Ctx {
    a_context()
        .settings(Settings {
            data_root: Some(PathBuf::from("/Volumes/media")),
            ..Settings::default()
        })
        .build()
        .with_volume(Arc::new(Drive::settling(readings)))
}

/// The wait, driven with a handful of looks and no interval at all.
async fn over(ctx: &Ctx, action: &Action) -> Result<(), Box<crate::error::Problem>> {
    waited(ctx, action, 3, Duration::ZERO).await
}

#[tokio::test]
async fn a_location_that_is_there_holds_nothing_up() {
    let ctx = ctx_reading(vec![Presence::On(7)]);
    assert!(grounded(&ctx, &Action::Up).await.is_ok());
}

#[tokio::test]
async fn a_location_that_turns_up_late_is_waited_for_rather_than_refused() {
    // The drive that spins up a few seconds after the login. Refusing on the
    // first reading would make every restart of a machine with an external
    // library a coin toss.
    let ctx = ctx_reading(vec![Presence::Gone, Presence::Gone, Presence::On(7)]);
    assert!(over(&ctx, &Action::Up).await.is_ok());
}

#[tokio::test]
async fn a_location_that_never_appears_stops_the_start_and_says_why() {
    // The whole point: the engine would otherwise make the directory on the
    // system disk and file a library into it while the real one is offline.
    let ctx = ctx_reading(vec![Presence::Gone]);

    let refused = over(&ctx, &Action::Up).await.err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(NO_DATA_LOCATION)
    );
    assert!(
        refused
            .as_ref()
            .is_some_and(|problem| problem.summary.contains("/Volumes/media")),
        "it names the location that is missing"
    );
    assert!(
        refused.is_some_and(|problem| problem.meaning.contains("system disk")),
        "and what starting anyway would have done"
    );
}

#[tokio::test]
async fn a_reading_that_could_not_be_taken_is_not_an_absence() {
    // A permission error or an interrupted call says nothing about whether the
    // drive is there, and stopping a start over one would be stopping it over a
    // hiccup — the judgement the running guard makes, for the same reason.
    let ctx = ctx_reading(vec![Presence::Unknown]);
    assert!(grounded(&ctx, &Action::Up).await.is_ok());
}

#[tokio::test]
async fn nothing_but_a_start_is_held_to_it() {
    // A teardown blocked because a drive had been unplugged would refuse to tidy
    // up after exactly the accident it is being run about.
    let ctx = ctx_reading(vec![Presence::Gone]);
    for action in [
        Action::Down,
        Action::Stop(Vec::new()),
        Action::Restart(Vec::new()),
        Action::Pull(Vec::new()),
        Action::Config,
    ] {
        assert!(
            over(&ctx, &action).await.is_ok(),
            "{action:?} does not write into the data location"
        );
    }
}

#[tokio::test]
async fn starting_named_services_is_held_to_it_too() {
    // They write into the same location the whole form does, so the narrower
    // request is the same hazard with fewer containers in it.
    let ctx = ctx_reading(vec![Presence::Gone]);
    assert!(over(&ctx, &Action::Start(vec!["sonarr".to_owned()]))
        .await
        .is_err());
}

#[tokio::test]
async fn a_machine_with_no_data_location_has_nothing_to_prove() {
    let ctx = a_context()
        .settings(Settings::default())
        .build()
        .with_volume(Arc::new(Drive::settling(vec![Presence::Gone])));
    assert!(over(&ctx, &Action::Up).await.is_ok());
}

/// The ids of the shipped stack's services that mount the data location, or that do not.
fn shipped(mounting: bool) -> Vec<String> {
    lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK)
        .map(|manifest| manifest.services)
        .unwrap_or_default()
        .into_iter()
        .filter(|service| service.takes_data == mounting)
        .map(|service| service.id)
        .collect()
}

#[tokio::test]
async fn only_a_service_that_mounts_the_location_is_held_to_it_and_at_once() {
    let ctx = ctx_reading(vec![Presence::Gone]);
    let (mounting, other) = (shipped(true), shipped(false));
    assert!(!mounting.is_empty() && !other.is_empty());

    for service in mounting {
        let refused = over_the(&ctx, std::slice::from_ref(&service)).await.err();
        assert_eq!(
            refused.map(|problem| problem.code),
            Some(NO_DATA_LOCATION),
            "{service}"
        );
    }
    assert!(over_the(&ctx, &other).await.is_ok());
    assert!(over_the(&ctx, &[]).await.is_ok());
    assert!(
        over_the(&ctx, &["nobodys".to_owned()]).await.is_err(),
        "one nothing declares may mount it"
    );
}

#[tokio::test]
async fn a_plugin_nothing_has_recorded_is_judged_by_what_of_it_starts() {
    let ctx = ctx_reading(vec![Presence::Gone]);
    let mut reader = a_placed("reader", &[], None);
    reader.takes_data = true;
    let installed = an_installed("shelf", vec![reader, a_placed("shelf-adapter", &[], None)]);

    let every = over_a_plugin(&ctx, &installed, |_| true).await;
    let held = over_a_plugin(&ctx, &installed, |id| id != "reader").await;

    assert_eq!(
        every.err().map(|problem| problem.code),
        Some(NO_DATA_LOCATION)
    );
    assert!(held.is_ok());
}

#[tokio::test]
async fn a_rehearsal_and_a_machine_with_no_location_are_asked_nothing() {
    let mut rehearsing = ctx_reading(vec![Presence::Gone]);
    rehearsing.dry_run = true;
    assert!(once(&rehearsing).await.is_ok());
    let nowhere = a_context().settings(Settings::default()).build();
    assert!(once(&nowhere).await.is_ok());
    assert!(once(&ctx_reading(vec![Presence::Gone])).await.is_err());
    assert!(once(&ctx_reading(vec![Presence::On(7)])).await.is_ok());
}

/// A service the operator's overlay gives the location or a folder beneath it is held to it as
/// one that takes the library is, however the overlay writes that; one it gives a folder beside
/// it is not, and neither is anything where the engine runs elsewhere.
#[tokio::test]
async fn a_service_the_overlay_gives_a_folder_beneath_the_location_is_held_to_it() {
    let ctx = ctx_reading(vec![Presence::Gone]);
    let service = shipped(false).into_iter().next().unwrap_or_default();
    let named = std::slice::from_ref(&service);
    for (volume, held) in [
        ("/Volumes/media/books:/books", true),
        ("\"${DATA_ROOT}/books:/books:ro\"", true),
        ("\"${DATA_ROOT}:/all\"", true),
        ("$DATA_ROOT/books:/books", true),
        ("/Volumes/media-elsewhere/books:/books", false),
    ] {
        let dir = Scratch::new("grounded-overlay");
        let env = dir.join(".env");
        assert!(std::fs::write(&env, "DATA_ROOT=/Volumes/media\n").is_ok());
        let overlay = format!("services:\n  {service}:\n    volumes:\n      - {volume}\n");
        assert!(std::fs::write(crate::overlay::at(&env), overlay).is_ok());
        let mut ctx = ctx.clone();
        ctx.settings.env_file = Some(env);

        assert_eq!(over_the(&ctx, named).await.is_err(), held, "{volume}");
        let plugin = an_installed("shelf", vec![a_placed(&service, &[], None)]);
        let refused = over_a_plugin(&ctx, &plugin, |_| true).await.is_err();
        assert_eq!(refused, held, "{volume}");
        let launched = crate::app::engine::launching::Launch::of_a_plugin(&ctx, &plugin, named)
            .run(&["true".to_owned()])
            .await;
        assert_eq!(launched.is_err(), held, "{volume}");

        ctx.settings.docker = Target::at("tcp://192.168.1.9:2376", Origin::Variable);
        assert!(over_the(&ctx, named).await.is_ok(), "{volume}");
    }
}
