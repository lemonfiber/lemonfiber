//! What the engine brought back before the data drive was there.

use super::*;
use crate::ports::filesystem::Presence;
use lemonfiber_fixtures::mounted::Drive;
use lemonfiber_fixtures::support::Recording;

/// A machine asked to bring the library back, running `services` over a data drive that
/// answers with `looks` in turn and then the last for good, and what its `docker` was told.
fn machine(
    name: &str,
    services: &[&str],
    looks: Vec<Presence>,
    answer: Output,
) -> (Ctx, Arc<Recording>) {
    let engine = Reporting::holding(services, Lifecycle::Running, Health::Healthy)
        .mounting(&[("/data", "/data")]);
    let mut ctx = ctx_at(name, plugged_in(1_000), Arc::new(engine));
    ctx.settings.data_root = Some("/data".into());
    let runner = Arc::new(Recording::answering(Ok(answer)));
    ctx.seams.runner = runner.clone();
    asked_for_the_library(&ctx);
    let drive = Drive::settling(looks);
    (ctx.with_volume(Arc::new(drive)), runner)
}

/// Each call that has `docker` do `what` to a container by itself.
fn told(runner: &Recording, what: &str) -> Vec<String> {
    let alone = format!("docker {what} ");
    let calls = runner.seen().into_iter().map(|argv| argv.join(" "));
    calls.filter(|argv| argv.starts_with(&alone)).collect()
}

#[tokio::test(start_paused = true)]
async fn a_drive_still_away_stops_what_came_back_and_starts_nothing() {
    let services = ["jellyfin", "sonarr"];
    let (ctx, runner) = machine("boot-away", &services, vec![Presence::Gone], spoke(""));

    let refused = run(&ctx).await.err();

    let stops = told(&runner, "stop");
    assert!(!stops.is_empty() && stops.iter().all(|one| one == "docker stop id-jellyfin"));
    assert!(!runner.ran("up"), "nothing is started over it");
    let summary = refused.as_ref().map(|one| one.summary.clone());
    assert!(
        summary.as_ref().is_some_and(|said| {
            said.contains("The data drive is missing")
                && said.contains("Stopped: jellyfin")
                && said.contains("sonarr still runs over it; docker stop id-sonarr stops it")
        }),
        "{summary:?}"
    );
    assert!(refused
        .and_then(|one| one.remedies.first().cloned())
        .is_some_and(|remedy| remedy.detail.as_deref() == Some("lemonfiber up library")));
    assert_eq!(
        standing(&ctx),
        summary,
        "and it is said at the next command"
    );
}

#[tokio::test(start_paused = true)]
async fn one_that_cannot_be_stopped_is_named_with_why() {
    let stuck = refused("it is stuck");
    let (ctx, _) = machine("boot-stuck", &["jellyfin"], vec![Presence::Gone], stuck);
    let said = run(&ctx).await.err().map(|one| one.summary);
    assert!(
        said.as_ref().is_some_and(|said| said
            .contains("jellyfin could not be stopped: it is stuck")
            && !said.contains("Stopped:")),
        "{said:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_drive_that_turns_up_has_what_came_back_before_it_restarted() {
    let looks = vec![Presence::Gone, Presence::On(9)];
    let (ctx, runner) = machine("boot-late", &["jellyfin"], looks, spoke(""));
    let (ctx, heard) = listening(ctx);

    let _ = run(&ctx).await;

    assert_eq!(told(&runner, "restart"), ["docker restart id-jellyfin"]);
    assert!(told(&runner, "stop").is_empty());
    assert!(heard
        .said()
        .join("\n")
        .contains("so they were restarted: jellyfin"));
    assert!(runner.ran("up"), "and the start goes on");
}

#[tokio::test(start_paused = true)]
async fn a_drive_that_is_there_or_does_not_say_leaves_what_came_back_alone() {
    for (name, looks) in [
        ("boot-there", vec![Presence::On(9)]),
        ("boot-unsaid", vec![Presence::Unknown]),
        (
            "boot-turned-unsaid",
            vec![Presence::Gone, Presence::Unknown],
        ),
    ] {
        let (ctx, runner) = machine(name, &["jellyfin"], looks, spoke(""));
        let _ = run(&ctx).await;
        assert!(told(&runner, "stop").is_empty(), "{name}");
        assert!(told(&runner, "restart").is_empty(), "{name}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_drive_away_with_no_engine_to_ask_stops_nothing() {
    let (mut ctx, runner) = machine("boot-engineless", &[], vec![Presence::Gone], spoke(""));
    ctx.seams.engine = never_there();
    assert_eq!(
        held(&run(&ctx).await).as_deref(),
        Some(super::super::ENGINE_NEVER_CAME)
    );
    assert!(told(&runner, "stop").is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_rehearsed_boot_stops_nothing_over_a_drive_that_is_away() {
    let (ctx, runner) = machine(
        "boot-rehearsed",
        &["jellyfin"],
        vec![Presence::Gone],
        spoke(""),
    );
    let _ = run(&ctx.rehearsing()).await;
    assert!(told(&runner, "stop").is_empty());
}
