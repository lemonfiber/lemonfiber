use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::Reporting;

use super::{answered, came_up_within, Containers};
use crate::app::Ctx;
use crate::model::Unran;
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::media;

/// Where an adapter says whether its upstream answers.
const READY: &str = "/lemonfiber/adapter/v1/ready";

/// A machine reaching its media server moved into its plugin, answering as `http` does,
/// its engine holding `engine`.
fn machine(name: &str, http: Arc<Fake>, engine: Reporting) -> Ctx {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(name);
    let project = scratch.path().to_path_buf();
    std::mem::forget(scratch);
    let mut ctx = crate::test_support::a_context()
        .over(crate::test_support::embedded())
        .build()
        .with_http(http);
    ctx.settings.stack_dir = Some(project.clone());
    ctx.settings.env_file = Some(project.join(".env"));
    let mut ctx = media::reaching(ctx);
    ctx.seams.engine = Arc::new(engine);
    ctx
}

/// How many times an adapter was asked whether its upstream answers.
fn readied(http: &Fake) -> usize {
    http.requests()
        .iter()
        .filter(|request| request.url.ends_with(READY))
        .count()
}

/// What waiting for every service created again since `ctx`'s engine was first read
/// asked of `http`.
async fn waited(ctx: &Ctx, http: &Fake) -> usize {
    let before = Containers::read(ctx).await;
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    if let Some(manifest) = manifest {
        answered(ctx, &manifest, &before, &std::collections::BTreeSet::new()).await;
    }
    readied(http)
}

#[tokio::test(start_paused = true)]
async fn a_service_created_again_is_asked_through_its_adapter_until_it_answers() {
    let http = Fake::by_path_in_turn(vec![(
        READY,
        vec![Answer::reply(200, "false"), Answer::reply(200, "true")],
    )]);
    let ctx = machine(
        "recreated-asked",
        http.clone(),
        media::running().recreating_after(1, media::ADAPTER),
    );

    assert_eq!(waited(&ctx, &http).await, 2);
}

#[tokio::test(start_paused = true)]
async fn a_service_created_again_that_answers_at_once_is_asked_once() {
    let http = Fake::by_path(vec![(READY, Answer::reply(200, "true"))]);
    let ctx = machine(
        "recreated-at-once",
        http.clone(),
        media::running().recreating_after(1, media::ADAPTER),
    );

    assert_eq!(waited(&ctx, &http).await, 1);
}

#[tokio::test(start_paused = true)]
async fn a_service_created_again_whose_adapter_publishes_nothing_and_one_kept_are_not_asked() {
    let http = Fake::by_path(vec![(READY, Answer::reply(200, "true"))]);
    let unpublished = machine(
        "recreated-unpublished",
        http.clone(),
        Reporting::holding(&[media::ADAPTER], Lifecycle::Running, Health::Healthy)
            .recreating_after(1, media::ADAPTER),
    );
    assert_eq!(waited(&unpublished, &http).await, 0);

    let kept = machine("recreated-none", http.clone(), media::running());
    assert_eq!(waited(&kept, &http).await, 0);
}

/// What bringing up `started`, and every service created again since `ctx`'s engine was
/// first read, left not come up; one standing for the whole where the stack will not read.
async fn brought(ctx: &Ctx, started: &[&str]) -> Vec<Unran> {
    let before = Containers::read(ctx).await;
    let started: Vec<String> = started.iter().map(|one| (*one).to_owned()).collect();
    match ctx.stack.checked_manifest(ctx.today()) {
        Ok(manifest) => {
            let ctx = ctx.bounded(crate::patience::RESTART.longest());
            let halted = std::collections::BTreeSet::new();
            came_up_within(&ctx, &manifest, &before, &started, &halted).await
        }
        Err(failure) => vec![Unran {
            service: "the stack".to_owned(),
            because: failure.to_string(),
        }],
    }
}

/// Why the first of `unran` did not come up.
fn why(unran: &[Unran]) -> &str {
    unran.first().map_or("", |one| one.because.as_str())
}

/// The services named in `unran`, in order.
fn named(unran: &[Unran]) -> Vec<&str> {
    unran.iter().map(|one| one.service.as_str()).collect()
}

#[tokio::test(start_paused = true)]
async fn a_service_started_and_not_created_again_is_waited_on_until_it_answers() {
    let http = Fake::by_path_in_turn(vec![(
        READY,
        vec![Answer::reply(200, "false"), Answer::reply(200, "true")],
    )]);
    let ctx = machine("started-asked", http.clone(), media::running());

    assert_eq!(brought(&ctx, &[media::ADAPTER]).await, Vec::new());
    assert_eq!(readied(&http), 2);
}

#[tokio::test(start_paused = true)]
async fn an_adapter_that_never_says_its_upstream_answers_is_named_with_why() {
    let http = Fake::by_path(vec![(READY, Answer::reply(200, "false"))]);
    let ctx = machine(
        "recreated-never-ready",
        http.clone(),
        media::running().recreating_after(1, media::ADAPTER),
    );

    let unran = brought(&ctx, &[]).await;
    assert_eq!(named(&unran), [media::ADAPTER]);
    assert!(
        why(&unran).starts_with("it did not say its upstream answers within"),
        "{unran:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_service_that_never_becomes_healthy_is_named_with_how_it_stands_and_not_asked() {
    let http = Fake::by_path(vec![(READY, Answer::reply(200, "true"))]);
    let ctx = machine(
        "started-unhealthy",
        http.clone(),
        Reporting::holding(&[media::ADAPTER], Lifecycle::Running, Health::Unhealthy),
    );

    let unran = brought(&ctx, &[media::ADAPTER]).await;
    assert_eq!(named(&unran), [media::ADAPTER]);
    assert!(
        why(&unran)
            .starts_with("it did not become healthy within 120 seconds; its container is running"),
        "{unran:?}"
    );
    assert_eq!(readied(&http), 0);
}

#[tokio::test(start_paused = true)]
async fn an_adapter_that_cannot_be_asked_is_named_with_why_rather_than_skipped() {
    let http = Fake::by_path(vec![(READY, Answer::reply(200, "true"))]);
    let ctx = machine(
        "started-unpublished",
        http.clone(),
        Reporting::holding(&[media::ADAPTER], Lifecycle::Running, Health::Healthy),
    );

    let unran = brought(&ctx, &[media::ADAPTER]).await;
    assert_eq!(named(&unran), [media::ADAPTER]);
    assert!(
        why(&unran).starts_with("it could not be asked whether it answers:"),
        "{unran:?}"
    );
    assert_eq!(readied(&http), 0);
}

#[tokio::test(start_paused = true)]
async fn a_service_that_becomes_healthy_while_waited_on_is_then_asked_through_its_adapter() {
    let http = Fake::by_path(vec![(READY, Answer::reply(200, "true"))]);
    let ctx = machine(
        "started-settling",
        http.clone(),
        Reporting::holding(&[media::ADAPTER], Lifecycle::Running, Health::Unhealthy)
            .forwarding(&[(
                media::ADAPTER,
                "127.0.0.1",
                media::MOVED.port,
                media::MOVED.contract(),
            )])
            .settling_after(3),
    );

    assert_eq!(brought(&ctx, &[media::ADAPTER]).await, Vec::new());
    assert_eq!(readied(&http), 1);
}

#[tokio::test(start_paused = true)]
async fn a_service_that_runs_on_a_schedule_and_exits_is_not_waited_on() {
    let http = Fake::by_path(vec![(READY, Answer::reply(200, "true"))]);
    let ctx = machine("started-scheduled", http.clone(), media::running());
    let register = serde_json::json!({
        "installed": crate::scheduled::fixtures::installed(&[("configarr", Some("@daily"))])
    });
    let written = ctx.settings.env_file.as_ref().map(|env| {
        std::fs::write(
            env.with_file_name(crate::config::paths::PLUGINS),
            register.to_string(),
        )
    });
    assert!(matches!(written, Some(Ok(()))));

    assert_eq!(brought(&ctx, &["configarr"]).await, Vec::new());
    assert_eq!(readied(&http), 0);
}

#[tokio::test]
async fn a_container_running_paused_or_restarting_is_live_and_no_other_is() {
    for (lifecycle, live) in [
        (Lifecycle::Created, false),
        (Lifecycle::Running, true),
        (Lifecycle::Paused, true),
        (Lifecycle::Restarting, true),
        (Lifecycle::Exited, false),
        (Lifecycle::Removing, false),
        (Lifecycle::Dead, false),
    ] {
        let ctx = machine(
            &format!("recreated-live-{lifecycle:?}"),
            Fake::by_path(Vec::new()),
            Reporting::holding(&[media::ADAPTER], lifecycle, Health::None),
        );

        let containers = Containers::read(&ctx).await;

        assert_eq!(containers.live(media::ADAPTER), live, "{lifecycle:?}");
    }
}

/// Services that do not come up are waited on side by side, so five of them take no longer than
/// one, and each is named with why; one that is up holds nobody up and is asked at once.
#[tokio::test(start_paused = true)]
async fn five_services_that_do_not_come_up_end_within_one_bound() {
    let http = Fake::by_path(vec![(READY, Answer::reply(200, "true"))]);
    let five = ["bazarr", "nzbhydra2", "prowlarr", "radarr", "sonarr"];
    let down = Reporting::holding(&five, Lifecycle::Running, Health::Unhealthy);
    let mut ctx = machine(
        "started-five-down",
        http.clone(),
        media::running().alongside(down),
    );
    ctx.seams.clock = lemonfiber_fixtures::ports::Following::started();
    let began = tokio::time::Instant::now();

    let unran = brought(&ctx, &[&five[..], &[media::ADAPTER]].concat()).await;

    assert_eq!(named(&unran), five);
    assert!(
        unran.iter().all(|one| one
            .because
            .starts_with("it did not become healthy within 120 seconds")),
        "{unran:?}"
    );
    assert_eq!(began.elapsed(), crate::patience::RESTART.longest());
    assert_eq!(readied(&http), 1);
}

/// A part that does not come up is waited on once: the adapter in front of it, which runs, is
/// not asked for as long again, and is named with why.
#[tokio::test(start_paused = true)]
async fn an_adapter_whose_upstream_did_not_come_up_is_named_and_not_waited_on() {
    let http = Fake::by_path(vec![(READY, Answer::reply(200, "false"))]);
    let part = Reporting::holding(&["jellyfin"], Lifecycle::Exited, Health::None);
    let mut ctx = machine(
        "started-part-down",
        http.clone(),
        media::running().alongside(part),
    );
    ctx.seams.clock = lemonfiber_fixtures::ports::Following::started();
    let began = tokio::time::Instant::now();

    let unran = brought(&ctx, &["jellyfin", media::ADAPTER]).await;

    assert_eq!(named(&unran), ["jellyfin", media::ADAPTER]);
    assert!(
        unran.last().is_some_and(|one| one.because
            == "it was not asked whether its upstream answers, since jellyfin did not come up"),
        "{unran:?}"
    );
    assert_eq!(began.elapsed(), crate::patience::STILL.longest());
    assert_eq!(readied(&http), 0);
}

/// A service with no container, or whose container ended, is named once it stood still for long
/// enough. One created and waiting for what it depends on, one the engine is starting again and
/// one that is paused are waited on for as long as any other.
#[tokio::test(start_paused = true)]
async fn a_service_nothing_brings_up_any_more_is_not_waited_on() {
    let longest = crate::patience::RESTART.longest();
    let still = crate::patience::STILL.longest();
    for (standing, waited, said) in [
        (None, still, "it has no container"),
        (Some(Lifecycle::Exited), still, "its container is exited"),
        (Some(Lifecycle::Dead), still, "its container is dead"),
        (
            Some(Lifecycle::Created),
            longest,
            "its container is created",
        ),
        (Some(Lifecycle::Paused), longest, "its container is paused"),
        (
            Some(Lifecycle::Restarting),
            longest,
            "its container is restarting",
        ),
    ] {
        let held: &[&str] = if standing.is_some() { &["bazarr"] } else { &[] };
        let lifecycle = standing.unwrap_or(Lifecycle::Running);
        let engine = Reporting::holding(held, lifecycle, Health::None);
        let mut ctx = machine("started-over", Fake::by_path(Vec::new()), engine);
        ctx.seams.clock = lemonfiber_fixtures::ports::Following::started();
        let began = tokio::time::Instant::now();

        let unran = brought(&ctx, &["bazarr"]).await;

        assert_eq!(named(&unran), ["bazarr"], "{standing:?}");
        assert!(why(&unran).contains(said), "{unran:?}");
        let over = why(&unran)
            .starts_with("it does not run, and nothing started it again in 15 seconds; ");
        assert_eq!(
            (began.elapsed(), over),
            (waited, waited == still),
            "{standing:?}"
        );
    }
}

/// One whose container is there again before it stood still for that long came up.
#[tokio::test(start_paused = true)]
async fn a_service_whose_container_comes_back_in_time_came_up() {
    let runs = Reporting::holding(&["bazarr"], Lifecycle::Running, Health::Healthy);
    let none = Reporting::holding(&[], Lifecycle::Running, Health::Healthy);
    let engine = none.over(std::sync::Arc::new(runs.waking_after(7)));
    let ctx = machine("started-late", Fake::by_path(Vec::new()), engine);
    let began = tokio::time::Instant::now();

    assert_eq!(brought(&ctx, &["bazarr"]).await, Vec::new());

    assert_eq!(began.elapsed(), crate::patience::STILL.longest());
}

/// While a container is made anew beside the one it replaces, the service has one that was
/// created and is waited on, whatever became of the other.
#[tokio::test(start_paused = true)]
async fn a_service_being_made_anew_is_waited_on_beside_the_container_that_ended() {
    let of = |lifecycle| Reporting::holding(&["bazarr"], lifecycle, Health::None);
    let engine = of(Lifecycle::Exited).alongside(of(Lifecycle::Created));
    let ctx = machine("started-beside", Fake::by_path(Vec::new()), engine);
    let began = tokio::time::Instant::now();

    assert_eq!(named(&brought(&ctx, &["bazarr"]).await), ["bazarr"]);

    assert_eq!(began.elapsed(), crate::patience::RESTART.longest());
}

/// A service the operator's overlay has do one thing and end came up once it ended well. One
/// that ended badly did not, and nor did one that is there to go on running.
#[tokio::test(start_paused = true)]
async fn a_service_that_does_one_thing_and_ends_well_came_up() {
    for (service, exit, up) in [("tidy", 0, true), ("tidy", 1, false), ("bazarr", 0, false)] {
        let engine = Reporting::holding(&[service], Lifecycle::Exited, Health::None).exiting(exit);
        let mut ctx = machine("started-done", Fake::by_path(Vec::new()), engine);
        let env = ctx.settings.env_file.clone().unwrap_or_default();
        let overlay = crate::overlay::at(&env);
        let written = "services:\n  tidy:\n    image: tidy:1\n  bazarr:\n    \
                       restart: unless-stopped\n";
        assert!(std::fs::write(&overlay, written).is_ok());
        ctx.settings.overlays = vec![overlay];

        let unran = brought(&ctx, &[service]).await;

        assert_eq!(
            unran.is_empty(),
            up,
            "{service} ended with {exit}: {unran:?}"
        );
    }
}
