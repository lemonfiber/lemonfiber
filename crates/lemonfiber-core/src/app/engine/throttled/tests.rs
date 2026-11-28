use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::support::{refused, spoke, Sequenced};

use super::{ran, throttled, LONGEST, WAITS};
use crate::error::codes::life::PULL_THROTTLED;
use crate::ports::process::Runner;

/// What the container engine wrote when a registry refused a pull for its rate limit, as
/// three runs of the substitutes workflow recorded it: during an install's start of
/// lidarr, in the middle of a layer of radarr, and as a pull was interrupted.
const RECORDED: [(&str, f64); 3] = [
    (
        " Image ghcr.io/lemonfiber/lidarr-adapter@sha256:76e73a57f33c41780957c4bb00c61e551a2ed660ef28a3f2884cc313b05fce36 Pulled \nerror from registry: retry-after: 871.419µs, allowed: 44000/minute",
        0.000_871_419,
    ),
    (
        " 7b15768d8948 Downloading 41.94MB\nerror from registry: retry-after: 1.182198ms, allowed: 44000/minute",
        0.001_182_198,
    ),
    (
        " Image ghcr.io/lemonfiber/radarr-adapter@sha256:e5522d5a0c01441c4907489304801273fe82c5f81c642320ff4b0e56fb311f6c Interrupted \nerror from registry: retry-after: 29.087µs, allowed: 44000/minute",
        0.000_029_087,
    ),
];

/// The line the engine says the rate limit in, as the first recording has it.
const LIMITED: &str = "error from registry: retry-after: 871.419µs, allowed: 44000/minute";

#[test]
fn the_rate_limit_is_recognised_as_the_engine_wrote_it_with_the_wait_it_named() {
    for (printed, seconds) in RECORDED {
        let asked = throttled(printed);
        assert!(
            asked.is_some_and(|wait| (wait.as_secs_f64() - seconds).abs() < 1e-9),
            "{printed}: {asked:?}"
        );
    }
    assert_eq!(
        throttled("error from registry: retry-after: 1m30s, allowed: 44000/minute"),
        Some(Duration::from_secs(90)),
        "every amount and its unit are read"
    );
    assert_eq!(
        throttled("error from registry: retry-after: soon"),
        Some(Duration::ZERO)
    );
    for other in [
        "error from registry: manifest unknown",
        "toomanyrequests: You have reached your pull rate limit",
        "Error response from daemon: Get \"https://ghcr.io/v2/\": net/http: TLS handshake timeout",
        "",
    ] {
        assert_eq!(throttled(other), None, "{other}");
    }
}

#[tokio::test(start_paused = true)]
async fn no_failure_but_the_rate_limit_runs_a_command_again() {
    for (answer, failed) in [
        (spoke(""), false),
        (refused("error from registry: manifest unknown"), true),
        (refused("no space left on device"), true),
    ] {
        let runner = Sequenced::answering(vec![Ok(answer), Ok(spoke(""))]);
        let heard = Heard::default();

        let output = ran(&heard, &|| runner.run(&[])).await;

        assert_eq!(runner.seen().len(), 1, "run once");
        assert!(heard.said().is_empty(), "{:?}", heard.said());
        assert_eq!(output.map(|output| !output.succeeded()).ok(), Some(failed));
    }
}

#[tokio::test(start_paused = true)]
async fn a_rate_limit_is_waited_out_and_each_wait_is_said_before_it_starts() {
    let runner = Sequenced::answering(vec![
        Ok(refused(RECORDED[0].0)),
        Ok(refused(
            "error from registry: retry-after: 1m30s, allowed: 44000/minute",
        )),
        Ok(spoke("")),
    ]);
    let heard = Heard::default();
    let started = tokio::time::Instant::now();

    let output = ran(&heard, &|| runner.run(&[])).await;

    assert!(output.is_ok_and(|output| output.succeeded()));
    assert_eq!(runner.seen().len(), 3);
    assert_eq!(
        started.elapsed(),
        WAITS[0] + Duration::from_secs(90),
        "each wait the longer of its own and the registry's"
    );
    assert_eq!(
        heard.said(),
        [
            "A registry refused an image for its rate limit, so lemonfiber waits 30 s and tries again (2 of 4)",
            "A registry refused an image for its rate limit, so lemonfiber waits 90 s and tries again (3 of 4)",
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_registry_naming_a_longer_wait_is_waited_for_up_to_the_longest() {
    let runner = Sequenced::answering(vec![
        Ok(refused("error from registry: retry-after: 2m30s")),
        Ok(refused("error from registry: retry-after: 1h")),
        Ok(spoke("")),
    ]);
    let heard = Heard::default();
    let started = tokio::time::Instant::now();

    let _ = ran(&heard, &|| runner.run(&[])).await;

    assert_eq!(started.elapsed(), Duration::from_secs(150) + LONGEST);
}

#[tokio::test(start_paused = true)]
async fn a_registry_still_refusing_after_every_try_is_refused_as_its_own_code() {
    let runner = Sequenced::answering((0..5).map(|_| Ok(refused(LIMITED))).collect());
    let heard = Arc::new(Heard::default());

    let unrun = ran(heard.as_ref(), &|| runner.run(&[])).await.err();
    assert_eq!(
        unrun.as_ref().map(ToString::to_string).as_deref(),
        Some("A registry refused an image for its rate limit 4 times, so nothing more was started (LIFE-16)"),
        "said as an update says why it stopped"
    );
    let refusal = unrun.map(|unrun| unrun.problem());

    assert_eq!(runner.seen().len(), 4, "the first run and three more");
    assert_eq!(heard.said().len(), 3);
    assert_eq!(refusal.as_ref().map(|one| one.code), Some(PULL_THROTTLED));
    assert_eq!(
        refusal.as_ref().map(|one| one.summary.as_str()),
        Some("A registry refused an image for its rate limit 4 times, so nothing more was started")
    );
    assert_eq!(refusal.and_then(|one| one.detail).as_deref(), Some(LIMITED));
}

#[tokio::test(start_paused = true)]
async fn a_last_try_the_registry_lets_through_is_what_the_command_came_to() {
    let mut answers: Vec<_> = (0..3).map(|_| Ok(refused(LIMITED))).collect();
    answers.push(Ok(spoke("started")));
    let runner = Sequenced::answering(answers);
    let heard = Heard::default();

    let output = ran(&heard, &|| runner.run(&[])).await;

    assert_eq!(runner.seen().len(), 4);
    assert_eq!(
        output.ok().map(|output| output.stdout).as_deref(),
        Some("started")
    );
}
