use std::sync::Arc;

use super::{after, before, load};
use crate::app::Ctx;
use crate::app::at_work::Working;
use crate::config::Settings;
use crate::ports::docker::{Container, Health, Lifecycle};
use crate::stack::compose::Action;
use crate::test_support::{Reporting, a_context};

/// A context over this engine whose records land in a directory of the test's own.
fn over(name: &str, engine: Reporting) -> Ctx {
    let dir_scratch = crate::app::fixtures::scratch(name);
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    a_context()
        .holding(dir_scratch)
        .engine(Arc::new(engine))
        .settings(Settings {
            env_file: Some(dir.join(".env")),
            ..Settings::default()
        })
        .build()
}

/// One exited container, by the id the fake engine gives it.
fn exited(service: &str) -> Container {
    Container {
        id: format!("id-{service}"),
        project: "lemonfiber".to_owned(),
        service: service.to_owned(),
        lifecycle: Lifecycle::Exited,
        health: Health::None,
        published: Vec::new(),
        mounts: Vec::new(),
        exit: Some(1),
        entry: None,
        networks: Vec::new(),
        inside: None,
        image_id: String::new(),
        one_off: false,
    }
}

fn named(services: &[&str]) -> Vec<String> {
    services
        .iter()
        .map(|service| (*service).to_owned())
        .collect()
}

/// A stop writes down the containers it stopped, and only those: a service the stop did
/// not address is read by its own exit code whatever state it is in.
#[tokio::test]
async fn a_stop_writes_down_the_containers_it_stopped() {
    let engine =
        Reporting::holding(&["gluetun", "sonarr"], Lifecycle::Exited, Health::None).exiting(1);
    let ctx = over("halted-a-stop-writes-down", engine);
    let gluetun = named(&["gluetun"]);

    after(&ctx, &Action::Stop(gluetun.clone()), &gluetun, Vec::new()).await;

    let halted = load(&ctx);
    assert!(halted.holds(&exited("gluetun")));
    assert!(
        !halted.holds(&exited("sonarr")),
        "a container the stop did not address fell over by itself"
    );
}

/// A start lets go of what it addresses before it runs, so a service that falls over on
/// the way back up reads as the failure it is rather than as the stop before it.
#[tokio::test]
async fn a_start_lets_go_of_what_it_addresses() {
    let engine =
        Reporting::holding(&["gluetun", "sonarr"], Lifecycle::Exited, Health::None).exiting(1);
    let ctx = over("halted-a-start-lets-go", engine);
    let both = named(&["gluetun", "sonarr"]);
    after(&ctx, &Action::Stop(Vec::new()), &both, Vec::new()).await;

    let curator = named(&["sonarr"]);
    before(&ctx, &Action::Start(curator.clone()), &curator);

    let halted = load(&ctx);
    assert!(!halted.holds(&exited("sonarr")), "started again, so let go");
    assert!(
        halted.holds(&exited("gluetun")),
        "not started, so still stopped"
    );
}

/// Only a stop writes, and a stop lets nothing go: a stop answered by the actions that run
/// nothing, and a second stop, leave what was written as it was.
#[tokio::test]
async fn only_a_stop_is_written_and_a_stop_lets_nothing_go() {
    let engine = Reporting::holding(&["gluetun"], Lifecycle::Exited, Health::None).exiting(1);
    let ctx = over("halted-only-a-stop", engine);
    let gluetun = named(&["gluetun"]);

    after(
        &ctx,
        &Action::Restart(gluetun.clone()),
        &gluetun,
        Vec::new(),
    )
    .await;
    assert!(
        !load(&ctx).holds(&exited("gluetun")),
        "a restart stops nothing"
    );

    after(&ctx, &Action::Stop(gluetun.clone()), &gluetun, Vec::new()).await;
    for action in [
        Action::Stop(gluetun.clone()),
        Action::Pull(Vec::new()),
        Action::Config,
    ] {
        before(&ctx, &action, &gluetun);
        assert!(load(&ctx).holds(&exited("gluetun")), "{action:?}");
    }
    before(&ctx, &Action::Down, &gluetun);
    assert!(
        !load(&ctx).holds(&exited("gluetun")),
        "taken down, so let go"
    );
}

/// A container still running after the stop was not stopped by it, and an engine that
/// will not answer leaves the record as it was rather than guessing.
#[tokio::test]
async fn only_a_container_that_is_down_is_written() {
    let running = Reporting::holding(&["gluetun"], Lifecycle::Running, Health::None);
    let ctx = over("halted-only-down", running);
    let gluetun = named(&["gluetun"]);
    after(&ctx, &Action::Stop(gluetun.clone()), &gluetun, Vec::new()).await;
    assert!(!load(&ctx).holds(&exited("gluetun")));

    let ctx = over("halted-unanswered", Reporting::absent());
    after(&ctx, &Action::Stop(gluetun.clone()), &gluetun, Vec::new()).await;
    assert_eq!(load(&ctx), crate::docker::Halted::default());
}

/// Until a stop is written down, a container it stopped reads as one still on its way.
#[tokio::test(start_paused = true)]
async fn what_a_stop_stopped_is_written_down_before_compose_is_said_to_be_done() {
    let listing = std::time::Duration::from_secs(1);
    let mut ctx = over("halted-written-first", Reporting::absent());
    ctx.seams.engine = Arc::new(lemonfiber_fixtures::support::Slowed {
        engine: Reporting::holding(&["gluetun"], Lifecycle::Exited, Health::None).exiting(137),
        listing,
        inside: std::time::Duration::ZERO,
    });
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(
        env.parent()
            .is_some_and(|dir| std::fs::create_dir_all(dir).is_ok())
    );
    let gluetun = named(&["gluetun"]);
    let action = Action::Stop(gluetun.clone());
    let working = crate::app::at_work::begun(&ctx, &action, &gluetun);
    assert_eq!(working.len(), 1);

    let writing = after(&ctx, &action, &gluetun, working);
    let meanwhile = async {
        tokio::time::sleep(listing / 2).await;
        (
            Working::now(&ctx) != Working::default(),
            load(&ctx).holds(&exited("gluetun")),
        )
    };
    let ((), while_writing) = tokio::join!(writing, meanwhile);

    assert_eq!(while_writing, (true, false));
    assert_eq!(Working::now(&ctx), Working::default());
    assert!(load(&ctx).holds(&exited("gluetun")));
}
