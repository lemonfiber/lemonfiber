//! The networks the engine holds for the project that the project no longer declares,
//! taken away before a start and only named by a rehearsal.

use std::sync::{Arc, Mutex};

use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::{Recording, Reporting, spoke};

use crate::app::{Command, Ctx, Outcome};
use crate::model::LifecycleReport;
use crate::ports::process::Runner;

/// What the project names each network the engine holds: one nothing declares any more,
/// and one the operator's overlay does.
const HELD: [(&str, &str); 2] = [("lemonfiber", "default"), ("lemonfiber", "theirs")];

/// The engine's name for the network the project no longer declares.
const STALE: &str = "lemonfiber_default";

/// Which networks were taken away by the time Compose was asked to bring anything up.
type AtUp = Arc<Mutex<Option<Vec<String>>>>;

/// A runner noting which networks were taken away by the time Compose is asked to bring
/// anything up, with where it notes them.
fn watching(networks: &Arc<Networked>) -> (Arc<Recording>, AtUp) {
    let at_up: AtUp = Arc::new(Mutex::new(None));
    let noted = Arc::clone(&at_up);
    let networks = Arc::clone(networks);
    let runner = Recording::answering(Ok(spoke(""))).on("up", move || {
        if let Ok(mut at_up) = noted.lock() {
            *at_up = Some(networks.taken());
        }
    });
    (Arc::new(runner), at_up)
}

/// The containers the engine runs for the project.
const RUNNING: [&str; 5] = ["prowlarr", "flaresolverr", "nzbhydra2", "trackarr", "caddy"];

/// An engine running `services` for the project.
pub(super) fn running(services: &[&str]) -> Reporting {
    Reporting::holding(
        services,
        crate::ports::docker::Lifecycle::Running,
        crate::ports::docker::Health::Healthy,
    )
}

/// A machine whose engine holds `HELD` and runs `RUNNING`, running the stack through
/// `runner`.
fn machine(name: &str, networks: &Arc<Networked>, runner: Arc<dyn Runner>) -> (Scratch, Ctx) {
    machine_running(name, networks, runner, running(&RUNNING))
}

/// A machine whose network engine holds `HELD` and whose engine is `engine`, running the
/// stack through `runner`.
pub(in crate::app::engine) fn machine_running(
    name: &str,
    networks: &Arc<Networked>,
    runner: Arc<dyn Runner>,
    engine: Reporting,
) -> (Scratch, Ctx) {
    let dir = Scratch::new(&format!("sweeping-{name}"));
    let config = dir.join("config");
    let data = dir.join("data").join("media");
    let _ = std::fs::create_dir_all(&config);
    let _ = std::fs::create_dir_all(&data);
    let env = config.join(".env");
    let _ = std::fs::write(&env, format!("DATA_ROOT={}\n", data.display()));
    let _ = std::fs::write(
        crate::overlay::at(&env),
        "services: {}\nnetworks:\n  theirs: {}\n",
    );
    let ctx = crate::test_support::a_context()
        .runner(runner)
        .engine(Arc::new(engine))
        .networks(networks.clone())
        .settings(crate::config::Settings {
            env_file: Some(env),
            stack_dir: Some(dir.join("data").join("stack")),
            data_root: Some(data),
            ..crate::config::Settings::default()
        })
        .build()
        .with_patience(std::time::Duration::ZERO);
    (dir, ctx)
}

/// What starting the indexer's form came to.
pub(in crate::app::engine) async fn started(ctx: &Ctx) -> Option<LifecycleReport> {
    match crate::app::dispatch(
        Command::Up {
            forms: vec!["search".to_owned()],
            offer: None,
        },
        ctx,
    )
    .await
    {
        Ok(Outcome::Lifecycle(report)) => Some(*report),
        _ => None,
    }
}

#[tokio::test]
async fn a_rehearsed_start_names_the_networks_it_would_take_away_and_takes_none() {
    let networks = Networked::holding(&HELD);
    let (_dir, ctx) = machine(
        "rehearsed",
        &networks,
        Arc::new(lemonfiber_fixtures::support::Scripted(Ok(spoke("")))),
    );

    let report = started(&ctx.rehearsing()).await;

    assert_eq!(
        report.map(|report| report.swept),
        Some(vec![STALE.to_owned()])
    );
    assert!(networks.taken().is_empty());
}

#[tokio::test]
async fn a_start_takes_away_what_the_project_no_longer_declares_before_anything_comes_up() {
    let networks = Networked::holding(&HELD);
    let (runner, at_up) = watching(&networks);
    let (_dir, ctx) = machine("started", &networks, runner);

    let report = started(&ctx).await;

    assert_eq!(
        report.map(|report| report.swept),
        Some(vec![STALE.to_owned()])
    );
    assert_eq!(networks.taken(), [STALE]);
    assert_eq!(
        at_up.lock().ok().and_then(|at_up| at_up.clone()),
        Some(vec![STALE.to_owned()]),
        "taken away before Compose was asked to bring anything up"
    );
}

#[tokio::test]
async fn a_network_that_will_not_go_is_said_and_the_start_goes_on() {
    let networks = Networked::refusing(&HELD);
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let (_dir, ctx) = machine(
        "refused",
        &networks,
        Arc::new(lemonfiber_fixtures::support::Scripted(Ok(spoke("")))),
    );
    let ctx = ctx.with_narrator(heard.clone() as Arc<dyn crate::ports::Narrator>);

    let report = started(&ctx).await;

    assert!(report.is_some_and(|report| report.status == Some(0)));
    assert!(
        heard
            .said()
            .iter()
            .any(|said| said.contains(STALE) && said.contains("could not be taken away"))
    );
}

#[tokio::test]
async fn a_start_whose_profiles_cannot_be_written_beside_the_project_brings_nothing_up() {
    let networks = Networked::holding(&HELD);
    let (runner, at_up) = watching(&networks);
    let (_dir, ctx) = machine("unprofiled", &networks, runner);
    let project = crate::app::project::directory(&ctx).unwrap_or_default();
    let _ = std::fs::create_dir_all(&project);
    let _ = std::fs::remove_file(project.join(".env"));
    let _ = std::fs::create_dir_all(project.join(".env"));

    assert!(started(&ctx).await.is_none());
    assert!(
        at_up.lock().is_ok_and(|at_up| at_up.is_none()),
        "Compose was not asked to bring anything up"
    );
}

#[tokio::test]
async fn a_rehearsed_teardown_takes_no_network_away_and_names_no_first_start() {
    let networks = Networked::holding(&HELD);
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (_dir, ctx) = machine("rehearsed-down", &networks, runner.clone());
    let teardown = crate::app::command::Teardown {
        forms: Vec::new(),
        wait: crate::app::engine::Waiting::Never,
    };

    let outcome = crate::app::dispatch(Command::Down(teardown), &ctx.rehearsing()).await;

    let Ok(Outcome::Lifecycle(report)) = outcome else {
        unreachable!("a rehearsed teardown reports what it would stop: {outcome:?}")
    };
    assert_eq!(report.first, crate::model::FirstStart::default());
    assert!(networks.taken().is_empty());
    assert!(!runner.ran("down"), "{:?}", runner.seen());
}

/// The service declaring egress whose egress carries it to no host, so none is written.
const TRACKER: &str = "tracker";

/// Record `ctx`'s machine as having installed the tracker, declaring an egress that reaches
/// no host until a setting nobody recorded opens one.
fn installing_tracker(ctx: &Ctx) {
    use lemonfiber_manifest::container::egressed::{Egress, Host, Opens};
    let mut tracker = crate::test_support::a_placed(TRACKER, &[], Some(6969));
    tracker.fields.egress = Some(Egress {
        hosts: Vec::new(),
        opens: vec![Opens {
            name: "Screenshot hosting".to_owned(),
            hosts: vec![Host {
                host: "api.pixhost.to".to_owned(),
                read_from: vec!["server/utils/pixhost.ts:8".to_owned()],
            }],
            settings: vec!["tracker:screenshots".to_owned()],
            plex_link: None,
        }],
        read_at: None,
    });
    let mut register = crate::plugin::Register::empty();
    let _ = register.record(crate::test_support::an_installed(TRACKER, vec![tracker]));
    let Some(at) = crate::app::plugins::kept_at(ctx) else {
        unreachable!("the machine names where its register is kept");
    };
    let _ = std::fs::write(at, register.to_json().unwrap_or_default());
}

/// The position among `seen` of the command taking the container `id` away.
pub(super) fn removing(seen: &[Vec<String>], id: &str) -> Option<usize> {
    seen.iter().position(|argv| {
        argv.first().map(String::as_str) == Some("docker")
            && argv.iter().any(|word| word == "rm")
            && argv.last().map(String::as_str) == Some(id)
    })
}

#[tokio::test]
async fn a_start_takes_away_an_egress_the_project_no_longer_writes_before_anything_comes_up() {
    let networks = Networked::holding(&HELD);
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (_dir, ctx) = machine_running(
        "egress",
        &networks,
        runner.clone(),
        running(&[
            "prowlarr",
            "flaresolverr",
            "nzbhydra2",
            "trackarr",
            "caddy",
            TRACKER,
            "tracker-egress",
            "prowlarr-egress",
            "uninstalled-egress",
            "stray",
        ]),
    );
    installing_tracker(&ctx);

    let report = started(&ctx).await;

    let seen = runner.seen();
    let up = seen
        .iter()
        .position(|argv| argv.iter().any(|word| word == "up"));
    assert!(report.is_some_and(|report| report.status == Some(0)));
    assert!(up.is_some(), "{seen:?}");
    assert!(removing(&seen, "id-tracker-egress").is_some(), "{seen:?}");
    assert!(removing(&seen, "id-tracker-egress") < up, "{seen:?}");
    for kept in [
        "id-prowlarr-egress",
        "id-uninstalled-egress",
        "id-stray",
        "id-prowlarr",
        "id-tracker",
    ] {
        assert_eq!(removing(&seen, kept), None, "{kept}: {seen:?}");
    }
}

#[tokio::test]
async fn a_rehearsed_start_takes_no_egress_away() {
    let networks = Networked::holding(&HELD);
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (_dir, ctx) = machine_running(
        "egress-rehearsed",
        &networks,
        runner.clone(),
        running(&[
            "prowlarr",
            "flaresolverr",
            "nzbhydra2",
            "trackarr",
            "caddy",
            TRACKER,
            "tracker-egress",
        ]),
    );
    installing_tracker(&ctx);

    let report = started(&ctx.rehearsing()).await;

    let seen = runner.seen();
    assert!(report.is_some(), "{seen:?}");
    assert_eq!(removing(&seen, "id-tracker-egress"), None, "{seen:?}");
}

#[tokio::test]
async fn a_teardown_takes_away_an_egress_the_project_no_longer_writes() {
    let networks = Networked::holding(&HELD);
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (_dir, ctx) = machine_running(
        "egress-down",
        &networks,
        runner.clone(),
        running(&[
            "prowlarr",
            "flaresolverr",
            "nzbhydra2",
            "trackarr",
            "caddy",
            TRACKER,
            "tracker-egress",
            "prowlarr-egress",
        ]),
    );
    installing_tracker(&ctx);
    let teardown = crate::app::command::Teardown {
        forms: Vec::new(),
        wait: crate::app::engine::Waiting::Never,
    };

    let outcome = crate::app::dispatch(Command::Down(teardown), &ctx).await;

    let seen = runner.seen();
    let down = seen
        .iter()
        .position(|argv| argv.iter().any(|word| word == "down"));
    assert!(matches!(outcome, Ok(Outcome::Lifecycle(_))), "{outcome:?}");
    assert!(down.is_some(), "{seen:?}");
    assert!(removing(&seen, "id-tracker-egress") > down, "{seen:?}");
    assert_eq!(removing(&seen, "id-prowlarr-egress"), None, "{seen:?}");
}

#[tokio::test]
async fn an_egress_that_will_not_go_is_said_and_the_start_goes_on() {
    let said = said_when_the_removal_answers(
        "egress-refused",
        Ok(lemonfiber_fixtures::support::refused("the engine is busy")),
    )
    .await;

    assert!(said.iter().any(|said| said.contains("id-tracker-egress")
        && said.contains("could not be taken away")
        && said.contains("the engine is busy")));
}

#[tokio::test]
async fn an_egress_the_engine_could_not_be_asked_to_remove_is_said_and_the_start_goes_on() {
    let said = said_when_the_removal_answers(
        "egress-unasked",
        Err(crate::ports::process::Failure::Unusable {
            program: "docker".to_owned(),
            reason: "the socket is gone".to_owned(),
        }),
    )
    .await;

    assert!(said.iter().any(|said| said.contains("id-tracker-egress")
        && said.contains("could not be taken away")
        && said.contains("docker could not be started: the socket is gone")));
}

/// What a start says, where it starts once each removal of an egress answers `removal`,
/// held to having started.
async fn said_when_the_removal_answers(
    name: &str,
    removal: Result<crate::ports::process::Output, crate::ports::process::Failure>,
) -> Vec<String> {
    let networks = Networked::holding(&HELD);
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let runner = lemonfiber_fixtures::support::Keyed::by_spoken(
        vec![("docker rm --force", removal)],
        Ok(spoke("")),
    );
    let (_dir, ctx) = machine_running(
        name,
        &networks,
        runner,
        running(&[
            "prowlarr",
            "flaresolverr",
            "nzbhydra2",
            "trackarr",
            "caddy",
            TRACKER,
            "tracker-egress",
        ]),
    );
    installing_tracker(&ctx);
    let ctx = ctx.with_narrator(heard.clone() as Arc<dyn crate::ports::Narrator>);

    let report = started(&ctx).await;

    assert!(report.is_some_and(|report| report.status == Some(0)));
    heard.said()
}

/// The containers of a machine a plugin with a fence was removed from: the fence it left
/// behind, one lemonfiber did not write, and the one of a service still in the project.
const LEFT: [&str; 8] = [
    "prowlarr",
    "flaresolverr",
    "nzbhydra2",
    "trackarr",
    "caddy",
    "byparr-fence",
    "theirs-fence",
    "flaresolverr-fence",
];

/// A machine running [`LEFT`], each but `theirs-fence` on an image of the fence's
/// repository, through `runner`.
fn left_behind(name: &str, runner: Arc<dyn Runner>) -> (Scratch, Ctx) {
    let (dir, mut ctx) = machine_running(name, &Networked::holding(&HELD), runner, running(&LEFT));
    ctx.seams.images = lemonfiber_fixtures::pulled::Pulled::identifying(&[
        ("ghcr.io/lemonfiber/fence:before", "image-byparr-fence"),
        ("ghcr.io/lemonfiber/fence:now", "image-flaresolverr-fence"),
        ("example.invalid/theirs", "image-theirs-fence"),
    ]);
    (dir, ctx)
}

#[tokio::test]
async fn a_start_takes_away_a_fence_left_beside_no_service_and_nothing_else_named_as_one() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (_dir, ctx) = left_behind("fence-left", runner.clone());

    let report = started(&ctx).await;

    let seen = runner.seen();
    let up = seen
        .iter()
        .position(|argv| argv.iter().any(|word| word == "up"));
    assert!(report.is_some_and(|report| report.status == Some(0)));
    assert!(removing(&seen, "id-byparr-fence").is_some(), "{seen:?}");
    assert!(removing(&seen, "id-byparr-fence") < up, "{seen:?}");
    for kept in ["id-theirs-fence", "id-flaresolverr-fence", "id-prowlarr"] {
        assert_eq!(removing(&seen, kept), None, "{kept}: {seen:?}");
    }
}

#[tokio::test]
async fn a_rehearsed_start_takes_no_fence_away() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (_dir, ctx) = left_behind("fence-rehearsed", runner.clone());

    assert!(started(&ctx.rehearsing()).await.is_some());

    let seen = runner.seen();
    assert_eq!(removing(&seen, "id-byparr-fence"), None, "{seen:?}");
}
