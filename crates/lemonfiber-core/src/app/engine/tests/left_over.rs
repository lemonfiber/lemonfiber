//! A start over containers of services the project no longer has: the pass service's own is
//! taken away and said in the household's words, and any other is named and left alone.

use std::sync::Arc;

use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_fixtures::support::{spoke, Recording};

use super::sweeping::{machine_running, removing, running, started};
use crate::app::{Command, Ctx};
use crate::model::LeftOver;
use crate::ports::docker::{Network, Shape};

/// The networks the engine holds that the project no longer declares: one only the pass
/// service runs on, one a service nothing declares runs on, and one nothing runs on.
const HELD: [(&str, &str); 3] = [
    ("lemonfiber", "pass__door"),
    ("lemonfiber", "old"),
    ("lemonfiber", "empty"),
];

/// Every container of the project: those the indexer's form declares, the pass service's and
/// one of a service nothing declares.
const RUNNING: [&str; 7] = [
    "prowlarr",
    "flaresolverr",
    "nzbhydra2",
    "trackarr",
    "caddy",
    "pass",
    "readarr",
];

/// The id of the image the pass service runs.
const PASS_IMAGE: &str = "image-pass";

/// A machine running [`RUNNING`] over `networks`, `passed` the image of the id
/// [`PASS_IMAGE`], and what runs its commands.
fn machine(name: &str, networks: &Arc<Networked>, passed: &str) -> (Scratch, Ctx, Arc<Recording>) {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let engine = running(&RUNNING)
        .labelled("pass", None, &["lemonfiber_pass__door"])
        .labelled("readarr", None, &["lemonfiber_old"]);
    let (dir, ctx) = machine_running(name, networks, runner.clone(), engine);
    let ctx = ctx.with_images(Pulled::identifying(&[(passed, PASS_IMAGE)]));
    (dir, ctx, runner)
}

/// The image of an earlier lemonfiber.
const EARLIER: &str = "ghcr.io/lemonfiber/lemonfiber:0.19.2";

/// What `readarr` is named as.
fn readarr(cut_off: bool) -> LeftOver {
    LeftOver {
        service: "readarr".to_owned(),
        remove: "docker rm --force id-readarr".to_owned(),
        cut_off,
    }
}

#[tokio::test]
async fn a_start_takes_the_pass_service_away_and_names_what_else_is_left() {
    let networks = Networked::holding(&HELD);
    let (_dir, ctx, runner) = machine("left-over", &networks, EARLIER);

    let Some(report) = started(&ctx).await else {
        unreachable!("the start goes through: {:?}", runner.seen())
    };

    let seen = runner.seen();
    let up = seen
        .iter()
        .position(|argv| argv.iter().any(|word| word == "up"));
    assert!(removing(&seen, "id-pass").is_some(), "{seen:?}");
    assert!(removing(&seen, "id-pass") < up, "{seen:?}");
    assert_eq!(removing(&seen, "id-readarr"), None, "{seen:?}");
    assert_eq!(report.left_over, vec![readarr(false)]);
    assert!(
        report
            .unwatched
            .as_deref()
            .is_some_and(|said| said.starts_with("Live TV does not play in a web browser")),
        "{:?}",
        report.unwatched
    );
    let mut taken = networks.taken();
    taken.sort_unstable();
    assert_eq!(taken, ["lemonfiber_empty", "lemonfiber_pass__door"]);
}

#[tokio::test]
async fn a_rehearsed_start_shows_both_and_touches_neither() {
    let networks = Networked::holding(&HELD);
    let (_dir, ctx, runner) = machine("left-over-rehearsed", &networks, EARLIER);

    let report = started(&ctx.rehearsing()).await;

    assert_eq!(
        report.map(|report| (report.unwatched.is_some(), report.left_over)),
        Some((true, vec![readarr(false)]))
    );
    assert_eq!(removing(&runner.seen(), "id-pass"), None);
    assert!(networks.taken().is_empty());
}

/// A container named as the pass service that runs another's image is not lemonfiber's own,
/// so it is named with the rest and its network left to it.
#[tokio::test]
async fn a_pass_running_another_image_is_left_alone() {
    let networks = Networked::holding(&HELD);
    let (_dir, ctx, runner) = machine("left-over-theirs", &networks, "example.invalid/pass:1");

    let report = started(&ctx).await;

    let named = report.map(|report| {
        let services: Vec<String> = report
            .left_over
            .into_iter()
            .map(|one| one.service)
            .collect();
        (report.unwatched, services)
    });
    assert_eq!(
        named,
        Some((None, vec!["pass".to_owned(), "readarr".to_owned()]))
    );
    assert_eq!(removing(&runner.seen(), "id-pass"), None);
    assert_eq!(networks.taken(), ["lemonfiber_empty"]);
}

/// A start that is refused takes the pass service away no more than it starts anything, and
/// leaves it the network it runs on.
#[tokio::test(start_paused = true)]
async fn a_refused_start_leaves_the_pass_service_running() {
    let networks = Networked::holding(&HELD);
    let (dir, ctx, runner) = machine("left-over-refused", &networks, EARLIER);
    let _ = std::fs::remove_dir_all(dir.join("data").join("media"));

    let refused = crate::app::dispatch(
        Command::Up {
            forms: vec!["search".to_owned()],
            offer: None,
        },
        &ctx,
    )
    .await;

    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(removing(&runner.seen(), "id-pass"), None);
    assert!(
        !networks
            .taken()
            .contains(&"lemonfiber_pass__door".to_owned()),
        "{:?}",
        networks.taken()
    );
}

/// A network the project needs the addresses of is taken from under a container left over,
/// which is said to be cut off.
#[tokio::test]
async fn a_network_the_project_needs_is_taken_and_what_ran_on_it_is_said_to_be_cut_off() {
    let networks = Networked::with(vec![Network {
        name: "lemonfiber_old".to_owned(),
        declared: "old".to_owned(),
        id: "old-0".to_owned(),
        shape: Shape {
            subnet: Some("10.80.0.0/16".to_owned()),
            ..Shape::default()
        },
        gateway: None,
        six: false,
    }]);
    let (_dir, ctx, runner) = machine("left-over-needed", &networks, EARLIER);

    let report = started(&ctx).await;

    assert_eq!(
        report.map(|report| report.left_over),
        Some(vec![readarr(true)]),
        "{:?}",
        runner.seen()
    );
    assert_eq!(networks.taken(), ["lemonfiber_old"]);
}

#[tokio::test]
async fn a_teardown_takes_the_pass_service_away_and_leaves_what_else_is_left() {
    let networks = Networked::holding(&HELD);
    let (_dir, ctx, runner) = machine("left-over-down", &networks, EARLIER);
    let teardown = crate::app::command::Teardown {
        forms: Vec::new(),
        wait: crate::app::engine::Waiting::Never,
    };

    let outcome = crate::app::dispatch(Command::Down(teardown), &ctx).await;

    let seen = runner.seen();
    assert!(outcome.is_ok(), "{outcome:?}");
    assert!(removing(&seen, "id-pass").is_some(), "{seen:?}");
    assert_eq!(removing(&seen, "id-readarr"), None, "{seen:?}");
}

/// A part the project holds back for what only the operator can give, and one still at an
/// earlier release's copy, are both the project's, stopped or not.
#[tokio::test]
async fn a_part_held_back_and_one_that_is_behind_are_never_left_over() {
    const BEHIND: &str = "seerr";
    let env_file =
        crate::test_support::env_at("left-over-parts", &crate::test_support::a_password());
    let stack = env_file.with_file_name("data").join("stack");
    let mut ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(stack),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build();
    crate::test_support::adapted::parts_recorded(&ctx);
    crate::test_support::aged(&ctx, BEHIND, |_| ());
    let Ok(manifest) = ctx.stack.manifest() else {
        unreachable!("the carried stack has a manifest");
    };
    let held: Vec<String> = crate::app::engine::holding::wanting(&ctx, &manifest)
        .into_iter()
        .map(|one| one.service)
        .collect();
    let Some(held) = held.first() else {
        unreachable!("a stack nobody configured holds a part back");
    };
    ctx.seams.engine = Arc::new(lemonfiber_fixtures::support::Reporting::holding(
        &[BEHIND, "seerr-adapter", "seerr-egress", held, "readarr"],
        crate::ports::docker::Lifecycle::Exited,
        crate::ports::docker::Health::None,
    ));
    let Ok(topology) = crate::app::project::topology(&ctx, &manifest) else {
        unreachable!("the register reads");
    };

    let left = crate::app::project::strays(&ctx, &topology).await;

    assert_eq!(left, vec![readarr(false)]);
}
