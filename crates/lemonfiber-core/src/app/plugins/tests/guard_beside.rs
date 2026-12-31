//! A second egress guard installed beside the stack's own, and what runs inside a guard's
//! network until one of them is chosen.

use super::*;
use crate::ports::docker::{Health, Lifecycle};
use lemonfiber_contract::capabilities::network::egress;
use lemonfiber_fixtures::http::Answer;
use lemonfiber_fixtures::support::Reporting;

/// The stack's own torrent client, which runs inside a guard's network.
const CLIENT: &str = "qbittorrent";

/// A plugin bringing a guard and the adapter in front of it.
fn guarding() -> String {
    super::speaking::speaking()
        .replace("media.serve", egress::CAPABILITY)
        .replace(
            "takes_data  = true\nmedia_types = [\"comics\"]\nconfig_path = \"/app/data\"\n",
            "config_path = \"/app/data\"\nshape       = \"egress-guard\"\n",
        )
}

/// A machine running the stack's own guard and the client, the coming guard's adapter
/// answering its contract, and what its engine is asked to run.
fn machine(name: &str) -> (Ctx, Arc<Recording>) {
    let spoken = format!("[\"{}@1\"]", egress::CAPABILITY);
    let told = super::speaking::about(&spoken, super::speaking::UPSTREAM);
    let mut routes = vec![
        ("/api/v1/libraries", Answer::reply(200, "[]")),
        ("/lemonfiber/adapter/v1/about", Answer::reply(200, &told)),
    ];
    for asked in ["secure", "up", "forwarded"] {
        let path = lemonfiber_contract::path(egress::CAPABILITY, egress::MAJOR, asked);
        routes.push((Box::leak(path.into_boxed_str()), Answer::reply(401, "")));
    }
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let mut ctx = proving(name, runner.clone(), Fake::by_path(routes));
    ctx.seams.engine = Arc::new(
        Reporting::holding(
            &["gluetun", CLIENT, "komga", "komga-adapter"],
            Lifecycle::Running,
            Health::Healthy,
        )
        .publishing(&[("komga-adapter", "127.0.0.1", 8080)]),
    );
    (ctx, runner)
}

/// Where in what `runner` ran `service` is first asked to `verb`.
fn asked(runner: &Recording, verb: &str, service: &str) -> Option<usize> {
    runner.seen().iter().position(|argv| {
        [verb, service]
            .iter()
            .all(|word| argv.iter().any(|said| said == word))
    })
}

/// The reading names the client as one that stops until a guard is chosen, and the install
/// stops it once the second guard holds; neither guard is stopped.
#[tokio::test]
async fn a_second_guard_stops_what_runs_behind_one_until_a_guard_is_chosen() {
    let (ctx, runner) = machine("guard-beside");

    let installed = report(installing(&ctx, &source("guard-beside", &guarding())).await);
    let install = installed.as_ref().and_then(|one| one.install.as_deref());

    assert_eq!(install.map(|one| one.recorded), Some(true), "{installed:?}");
    let stops: Vec<&str> = install
        .iter()
        .flat_map(|one| &one.contests)
        .filter(|one| one.stops)
        .map(|one| one.by.as_str())
        .collect();
    assert!(stops.contains(&CLIENT), "{stops:?}");
    assert!(
        install.is_some_and(|one| one.waiting.iter().any(|held| held.service == CLIENT)),
        "{installed:?}"
    );
    let seen = runner.seen();
    let stopped = asked(&runner, "stop", CLIENT);
    assert!(stopped > asked(&runner, "up", "komga"), "{seen:?}");
    assert_eq!(asked(&runner, "stop", "gluetun"), None, "{seen:?}");
    assert_eq!(asked(&runner, "stop", "komga"), None, "{seen:?}");
}
