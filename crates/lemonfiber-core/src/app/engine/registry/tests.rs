use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::support::{Sequenced, refused, spoke};

use super::passing::{cut_off, decides, pinned, throttled};
use super::{FETCHING, LONGEST, WAITS, ran, ran_of};
use crate::error::codes::life::PULL_THROTTLED;
use crate::ports::process::{Output, Runner};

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

/// What is said where every try for an image failed to fetch it.
const TRIED: &str = "lemonfiber tried 4 times to fetch an image pinned by its digest";

/// The line the engine says the rate limit in, as the first recording has it.
const LIMITED: &str = "error from registry: retry-after: 871.419µs, allowed: 44000/minute";

/// What the container engine wrote when a registry could not resolve an image pinned by its
/// digest, as a run of the substitutes workflow recorded it during an install's start of
/// lidarr.
const UNRESOLVED: &str = "Error response from daemon: failed to resolve reference \"lscr.io/linuxserver/lidarr@sha256:d5d36bde027db0f0a220998405133b91f2e0bb72126a581677457c05a251d6e4\": lscr.io/linuxserver/lidarr@sha256:d5d36bde027db0f0a220998405133b91f2e0bb72126a581677457c05a251d6e4: not found";

/// The same refusal for an image named by its tag, which may name another image tomorrow.
const UNRESOLVED_TAG: &str = "Error response from daemon: failed to resolve reference \"lscr.io/linuxserver/lidarr:latest\": lscr.io/linuxserver/lidarr:latest: not found";

/// What Compose wrote when the request for the manifest of an image pinned by its digest
/// timed out in its TLS handshake, as a run of the substitutes workflow recorded it during an
/// install's start of radarr: its own line naming the image, then the daemon's.
const UNREACHED: &str = " Image lscr.io/linuxserver/radarr@sha256:77dff080a4596fc5d13ed3af0753aa34747d7b600b8d7b831b6f5bb9e1cbeb9b Error failed to copy: httpReadSeeker: failed open: failed to do request: Get \"https://lscr.io/v2/linuxserver/radarr/manifests/sha256:77dff080a4596fc5d13ed3af0753aa34747d7b600b8d7b831b6f5bb9e1cbeb9b\": net/http: TLS handshake timeout\nError response from daemon: failed to copy: httpReadSeeker: failed open: failed to do request: Get \"https://lscr.io/v2/linuxserver/radarr/manifests/sha256:77dff080a4596fc5d13ed3af0753aa34747d7b600b8d7b831b6f5bb9e1cbeb9b\": net/http: TLS handshake timeout";

/// The daemon's line of [`UNREACHED`] alone, naming no reference.
const UNREACHED_DAEMON: &str = "Error response from daemon: failed to copy: httpReadSeeker: failed open: failed to do request: Get \"https://lscr.io/v2/linuxserver/radarr/manifests/sha256:77dff080a4596fc5d13ed3af0753aa34747d7b600b8d7b831b6f5bb9e1cbeb9b\": net/http: TLS handshake timeout";

/// What a run of the substitutes workflow recorded during an install's start of lidarr,
/// pinned by its digest: Compose naming the image as it pulled, then the request for a
/// manifest under the `sha256-` tag of a digest that timed out in its TLS handshake.
const REFERRED: &str = " Image lscr.io/linuxserver/lidarr@sha256:d5d36bde027db0f0a220998405133b91f2e0bb72126a581677457c05a251d6e4 Pulling \n 154bf03a4dac Downloading 15.73MB\nfailed to do request: Get \"https://lscr.io/v2/linuxserver/lidarr/manifests/sha256-bfd89a0549ab9c8dd2e77725e31de7ef00474d565eb7fae49e2a8388614c39a7\": net/http: TLS handshake timeout";

/// [`REFERRED`] for lidarr named by its tag, beside an adapter pinned by its digest: a tag is
/// fetched through manifests named by their digests too.
const REFERRED_TAG: &str = " Image ghcr.io/lemonfiber/lidarr-adapter@sha256:07e4b61872aced14a0a7a7eb6c700d56a71e02cb4c94316a40c3b753a4a4b1a3 Pulled \n Image lscr.io/linuxserver/lidarr:latest Pulling \n 154bf03a4dac Downloading 15.73MB\nfailed to do request: Get \"https://lscr.io/v2/linuxserver/lidarr/manifests/sha256-bfd89a0549ab9c8dd2e77725e31de7ef00474d565eb7fae49e2a8388614c39a7\": net/http: TLS handshake timeout";

/// What a run of the substitutes workflow recorded during an install's start of radarr, pinned
/// by its digest: every layer there, then the request for the referrers of a digest that timed
/// out in its TLS handshake.
const REFERRERS: &str = " Image lscr.io/linuxserver/radarr@sha256:07d984c203ea7f124d7382cf8155b3a84737f2d7877447259c9d20b69702d994 Pulling \n 1ff61ef1ead6 Pull complete 0B\nfailed to do request: Get \"https://lscr.io/v2/linuxserver/radarr/referrers/sha256:a76dc2e3af2e87824995f93005e873f9d0db500e649ec39779dd3b1902faa85d\": net/http: TLS handshake timeout";

/// The image a run of the substitutes workflow fetched by a command of its own.
const ALONE: &str = "docker.io/valkey/valkey@sha256:63acba13b60aa26caba528dd1db935fc635607daf043cd49f76162187059784c";

/// What that command wrote where the registry's server failed the request for a layer: no line
/// names the image as Compose names one.
const LAYER_FAILED: &str = "docker.io/valkey/valkey@sha256:63acba13b60aa26caba528dd1db935fc635607daf043cd49f76162187059784c: Pulling from valkey/valkey\nunknown: failed to copy: httpReadSeeker: failed open: unexpected status from GET request to https://registry-1.docker.io/v2/valkey/valkey/blobs/sha256:cd29c206750d017aa918f55ea82385f76847b81e076f87585bd59d4bf4d962b7: 502 Bad Gateway";

/// What a run of the substitutes workflow recorded during an install's start of emby, pinned
/// by its digest: Compose naming the image as it pulled, then the registry's server failing
/// the request for a manifest named by its digest.
const FAILING: &str = " Image docker.io/emby/embyserver@sha256:3313223be3d014300d53f75e4d3ea891848125b9a36058dca366d6333af5d808 Pulling \n 117b6fd44e85 Downloading 2.487MB\nunknown: failed to copy: httpReadSeeker: failed open: unexpected status from GET request to https://registry-1.docker.io/v2/emby/embyserver/manifests/sha256:5a0fe93f6018f91a94ac5fede77056d44dbe470e3a67cc7327e7ee50403e6bfd: 502 Bad Gateway";

/// What a run of the substitutes workflow recorded during an install's start of byparr, both
/// its images pinned by their digests: Compose naming each, then the connection a layer came
/// over reset.
const CUT_OFF: &str = " Image ghcr.io/thephaseless/byparr@sha256:c66fa161187b8fa527bfad7eefa2647ea1c553f77df68cbffd6fe83366d1787b Pulling \n Image ghcr.io/lemonfiber-plugins/byparr@sha256:55839f62954145a4c219baf526d099695c95bc3962529598d46774b582343551 Pulled \n bcc187d3f544 Downloading 55.57MB\nfailed to copy: read tcp 10.0.128.9:39678->185.199.109.154:443: read: connection reset by peer";

/// Why [`CUT_OFF`] stopped, as the engine wrote it.
const RESET: &str =
    "read tcp 10.0.128.9:39678->185.199.109.154:443: read: connection reset by peer";

/// The address a layer is fetched from.
const LAYER: &str = "https://ghcr.io/v2/thephaseless/byparr/blobs/sha256:bcc187d3f544";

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
    for (said, seconds) in [
        ("toomanyrequests: You have reached your pull rate limit", 0),
        (
            "error from registry: You have reached your unauthenticated pull rate limit. https://www.docker.com/increase-rate-limit",
            0,
        ),
        (
            "failed to copy: httpReadSeeker: failed open: unexpected status from GET request to https://ghcr.io/v2/hotio/base/blobs/sha256:9e1d: 429 Too Many Requests",
            0,
        ),
        (
            "toomanyrequests: retry-after: 45s, allowed: 44000/minute",
            45,
        ),
    ] {
        assert_eq!(
            throttled(said),
            Some(Duration::from_secs(seconds)),
            "{said}"
        );
    }
    for other in [
        "error from registry: manifest unknown",
        "Error response from daemon: Get \"https://ghcr.io/v2/\": net/http: TLS handshake timeout",
        "",
    ] {
        assert_eq!(throttled(other), None, "{other}");
    }
}

#[test]
fn an_image_pinned_by_its_digest_is_recognised_where_the_engine_could_not_resolve_it() {
    assert!(pinned(UNRESOLVED));
    assert!(pinned(&format!(" Image lidarr Pulling \n{UNRESOLVED}\n")));
    for other in [
        UNRESOLVED_TAG,
        "lscr.io/linuxserver/lidarr@sha256:d5d36bde: not found",
        "error from registry: manifest unknown",
        "failed to resolve reference \"",
        "",
    ] {
        assert!(!pinned(other), "{other}");
    }
}

#[test]
fn an_image_pinned_by_its_digest_is_recognised_where_a_request_for_its_manifest_failed() {
    assert!(pinned(UNREACHED));
    assert!(pinned(REFERRED));
    assert!(pinned(REFERRERS));
    assert!(pinned(&format!(
        " Image lscr.io/linuxserver/radarr@sha256:77dff080a4596fc5d13ed3af0753aa34747d7b600b8d7b831b6f5bb9e1cbeb9b Pulling \n{UNREACHED_DAEMON}"
    )));
    assert!(
        pinned(
            "Unable to find image 'nginx@sha256:0d17b565c37bcbd895e9d92315a05c1c3c9a29f762b011a10c54a66cd53c9b31' locally\nfailed to do request: Get \"https://registry-1.docker.io/v2/library/nginx/manifests/sha256:0d17b565c37bcbd895e9d92315a05c1c3c9a29f762b011a10c54a66cd53c9b31\": net/http: TLS handshake timeout"
        ),
        "an image of the default registry is named as an image builder names it"
    );
}

#[test]
fn an_image_pinned_by_its_digest_is_recognised_where_the_registry_failed_itself() {
    assert!(pinned(FAILING));
    assert!(pinned(
        &FAILING.replace("502 Bad Gateway", "503 Service Unavailable")
    ));
    for other in [
        "unexpected status from ",
        &FAILING.replace("502 Bad Gateway", "404 Not Found"),
        &FAILING.replace("502 Bad Gateway", "401 Unauthorized"),
        &FAILING.replace(": 502 Bad Gateway", ""),
        &FAILING.replace("/manifests/sha256:", "/blobs/sha256:"),
        &FAILING.replace("embyserver@sha256:", "embyserver:"),
    ] {
        assert!(!pinned(other), "{other}");
    }
}

#[test]
fn a_failed_request_for_an_image_named_by_its_tag_is_not_recognised() {
    for other in [
        UNREACHED_DAEMON,
        REFERRED_TAG,
        &UNREACHED.replace(
            "radarr@sha256:77dff080a4596fc5d13ed3af0753aa34747d7b600b8d7b831b6f5bb9e1cbeb9b",
            "radarr:latest",
        ),
        &REFERRED.replace("/v2/linuxserver/lidarr/", "/v2/linuxserver/radarr/"),
        &REFERRED.replace("lscr.io/v2/", "ghcr.io/v2/"),
        &REFERRED.replace("/manifests/sha256-", "/manifests/latest-"),
        &REFERRED.replace("/manifests/sha256-", "/blobs/sha256-"),
        "Error response from daemon: Get \"https://ghcr.io/v2/\": net/http: TLS handshake timeout",
        "failed to do request: ",
    ] {
        assert!(!pinned(other), "{other}");
    }
}

#[test]
fn a_layer_cut_off_is_recognised_however_the_connection_or_the_registry_ended_it() {
    for why in [
        RESET.to_owned(),
        "read tcp 10.0.128.9:39678->185.199.109.154:443: i/o timeout".to_owned(),
        "unexpected EOF".to_owned(),
        "stream error: stream ID 5; INTERNAL_ERROR; received from peer".to_owned(),
        "http2: server sent GOAWAY and closed the connection; LastStreamID=5, ErrCode=NO_ERROR, debug=\"\"".to_owned(),
        "http2: client connection lost".to_owned(),
        format!("httpReadSeeker: failed open: failed to do request: Get \"{LAYER}\": dial tcp 185.199.109.154:443: connect: connection refused"),
        format!("httpReadSeeker: failed open: unexpected status from GET request to {LAYER}: 503 Service Unavailable"),
    ] {
        assert!(cut_off(&CUT_OFF.replace(RESET, &why)), "{why}");
    }
    assert!(cut_off(&CUT_OFF.replace(
        &format!("failed to copy: {RESET}"),
        "short read: expected 5242880 bytes but got 1048576: unexpected EOF"
    )));
    assert!(cut_off(&format!(
        "Unable to find image 'nginx@sha256:0d17b565c37b' locally\nfailed to copy: {RESET}"
    )));
}

#[test]
fn a_request_that_faltered_is_recognised_wherever_it_was_addressed() {
    let token = "failed to copy: httpReadSeeker: failed open: failed to authorize: failed to fetch anonymous token: Get \"https://auth.docker.io/token?service=registry.docker.io\": ";
    let daemon = "Error response from daemon: Get \"https://registry-1.docker.io/v2/\": ";
    for why in [
        "net/http: TLS handshake timeout",
        "dial tcp 203.0.113.7:443: i/o timeout",
        "context deadline exceeded (Client.Timeout exceeded while awaiting headers)",
        "context deadline exceeded",
        "dial tcp 203.0.113.7:443: connect: connection timed out",
        "read tcp 10.0.0.2:39678->203.0.113.7:443: read: connection reset by peer",
        "dial tcp 203.0.113.7:443: connect: connection refused",
        "unexpected EOF",
        "EOF",
        "dial tcp: lookup auth.docker.io: Temporary failure in name resolution",
        "dial tcp: lookup auth.docker.io on 127.0.0.53:53: server misbehaving",
    ] {
        for before in [token, daemon] {
            let said = CUT_OFF.replace(
                &format!("failed to copy: {RESET}"),
                &format!("{before}{why}"),
            );
            assert!(cut_off(&said), "{said}");
            assert!(said.lines().last().is_some_and(decides), "{said}");
            assert!(
                !cut_off(&said.replace("@sha256:55839f", ":55839f")),
                "{said}"
            );
        }
    }
    for status in [500, 502, 503, 504] {
        for said in [
            format!(
                "unexpected status from GET request to https://auth.docker.io/token: {status} No"
            ),
            format!("unexpected status code {LAYER}: {status} No"),
            format!("Error response from daemon: received unexpected HTTP status: {status} No"),
        ] {
            let said = CUT_OFF.replace(&format!("failed to copy: {RESET}"), &said);
            assert!(cut_off(&said), "{said}");
            assert!(said.lines().last().is_some_and(decides), "{said}");
            assert!(
                !cut_off(&said.replace(&status.to_string(), "401")),
                "{said}"
            );
        }
    }
}

#[test]
fn a_request_refused_for_good_is_not_recognised() {
    for why in [
        "Get \"https://registry-1.docker.io/v2/\": x509: certificate signed by unknown authority",
        "Get \"https://registry-1.docker.io/v2/\": dial tcp: lookup registry-1.docker.io: no such host",
        "Get \"https://registry-1.docker.io/v2/",
        "pull access denied for valkey/valkey, repository does not exist or may require 'docker login'",
        "manifest for valkey/valkey not found: manifest unknown: manifest unknown",
        "failed to register layer: write /usr/lib/x: no space left on device",
        "signature verification failed",
        "dependency failed to start: read tcp: connection reset by peer",
    ] {
        let said = CUT_OFF.replace(&format!("failed to copy: {RESET}"), why);
        assert!(!cut_off(&said) && !pinned(&said), "{said}");
        assert_eq!(throttled(&said), None, "{said}");
    }
}

/// An image the core hands the engine alone is fetched again where the engine's own words name
/// none as it is fetched, and not where the core names it by its tag.
#[tokio::test(start_paused = true)]
async fn an_image_fetched_by_a_command_of_its_own_is_tried_again_by_the_reference_it_was_given() {
    let tagged = "docker.io/valkey/valkey:9";
    let daemon = "Error response from daemon: Get \"https://registry-1.docker.io/v2/\": net/http: TLS handshake timeout";
    for (image, said, runs) in [
        (ALONE, LAYER_FAILED, 2),
        (ALONE, daemon, 2),
        (ALONE, "manifest unknown", 1),
        (tagged, daemon, 1),
    ] {
        let runner = Sequenced::answering(vec![Ok(refused(said)), Ok(spoke(""))]);
        let heard = Heard::default();

        let output = ran_of(&heard, image, &|| runner.run(&[])).await;

        assert_eq!(runner.seen().len(), runs, "{image}: {said}");
        assert_eq!(heard.said().len(), runs - 1, "{:?}", heard.said());
        assert_eq!(output.is_ok_and(|output| output.succeeded()), runs == 2);
    }
}

#[test]
fn a_layer_not_copied_for_any_other_reason_is_not_recognised() {
    for why in [
        "write /var/lib/containerd/ingest/data: no space left on device".to_owned(),
        "stream error: stream ID 5; PROTOCOL_ERROR".to_owned(),
        format!("httpReadSeeker: failed open: content at {LAYER} not found: not found"),
        format!(
            "httpReadSeeker: failed open: unexpected status from GET request to {LAYER}: 403 Forbidden"
        ),
        "httpReadSeeker: failed open: failed to authorize: failed to fetch anonymous token"
            .to_owned(),
        String::new(),
    ] {
        assert!(!cut_off(&CUT_OFF.replace(RESET, &why)), "{why}");
    }
    assert!(!cut_off(&CUT_OFF.replace("failed to copy: ", "")));
}

#[test]
fn a_layer_cut_off_is_not_recognised_where_an_image_is_named_by_its_tag_or_none_is_named() {
    assert!(!cut_off(&CUT_OFF.replace(
        "ghcr.io/lemonfiber-plugins/byparr@sha256:55839f62954145a4c219baf526d099695c95bc3962529598d46774b582343551",
        "ghcr.io/lemonfiber-plugins/byparr:latest"
    )));
    assert!(!cut_off(&format!("failed to copy: {RESET}")));
}

#[test]
fn a_line_decides_a_run_again_where_it_names_the_rate_limit_an_image_or_a_failed_fetch() {
    assert!(decides(LIMITED));
    assert!(decides(UNRESOLVED));
    assert!(decides(UNREACHED_DAEMON));
    for recorded in [REFERRED, FAILING, CUT_OFF] {
        assert!(
            recorded
                .lines()
                .all(|line| decides(line) != line.contains("Downloading"))
        );
    }
    assert!(!decides(UNRESOLVED_TAG));
    assert!(
        decides(" Image lscr.io/linuxserver/lidarr:latest Pulling "),
        "an image named by its tag keeps a layer cut off beside it from counting"
    );
    assert!(decides(
        "short read: expected 5242880 bytes but got 1048576: unexpected EOF"
    ));
    assert!(!decides(" 7b15768d8948 Downloading 41.94MB"));
}

#[tokio::test(start_paused = true)]
async fn no_failure_but_the_rate_limit_or_an_unfetched_digest_runs_a_command_again() {
    for (answer, failed) in [
        (spoke(""), false),
        (spoke(UNRESOLVED), false),
        (spoke(UNREACHED), false),
        (refused("error from registry: manifest unknown"), true),
        (refused("no space left on device"), true),
        (refused(UNRESOLVED_TAG), true),
        (refused(UNREACHED_DAEMON), true),
        (refused(REFERRED_TAG), true),
        (spoke(CUT_OFF), false),
        (refused(&format!("failed to copy: {RESET}")), true),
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
        Some(
            "A registry refused an image for its rate limit 4 times, so nothing more was started (LIFE-16)"
        ),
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

#[tokio::test(start_paused = true)]
async fn an_unresolved_digest_is_tried_again_and_each_wait_is_said_before_it_starts() {
    let runner = Sequenced::answering(vec![
        Ok(refused(UNRESOLVED)),
        Ok(refused(UNRESOLVED)),
        Ok(spoke("started")),
    ]);
    let heard = Heard::default();
    let started = tokio::time::Instant::now();

    let output = ran(&heard, &|| runner.run(&[])).await;

    assert!(output.is_ok_and(|output| output.succeeded()));
    assert_eq!(runner.seen().len(), 3);
    assert_eq!(started.elapsed(), FETCHING[0] + FETCHING[1]);
    assert_eq!(
        heard.said(),
        [
            "lemonfiber could not fetch an image pinned by its digest, so it waits 10 s and tries again (2 of 4)",
            "lemonfiber could not fetch an image pinned by its digest, so it waits 20 s and tries again (3 of 4)",
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_manifest_request_failed_for_a_digest_is_tried_again_as_an_unresolved_one_is() {
    let mut answers = vec![Ok(refused(CUT_OFF)), Ok(refused(FAILING))];
    answers.push(Ok(Output {
        status: Some(1),
        stdout: REFERRED.lines().next().unwrap_or_default().to_owned(),
        stderr: REFERRED.lines().last().unwrap_or_default().to_owned(),
    }));
    answers.push(Ok(spoke("started")));
    let runner = Sequenced::answering(answers);
    let heard = Heard::default();
    let started = tokio::time::Instant::now();

    let output = ran(&heard, &|| runner.run(&[])).await;

    assert!(output.is_ok_and(|output| output.succeeded()));
    assert_eq!(runner.seen().len(), 4);
    assert_eq!(started.elapsed(), FETCHING.iter().sum::<Duration>());
    assert_eq!(
        heard.said(),
        [
            "lemonfiber could not fetch an image pinned by its digest, so it waits 10 s and tries again (2 of 4)",
            "lemonfiber could not fetch an image pinned by its digest, so it waits 20 s and tries again (3 of 4)",
            "lemonfiber could not fetch an image pinned by its digest, so it waits 40 s and tries again (4 of 4)",
        ],
        "a reference on one stream and the failed request on the other are one answer"
    );
}

#[tokio::test(start_paused = true)]
async fn a_digest_still_unresolved_after_every_try_is_what_the_command_came_to() {
    let runner = Sequenced::answering((0..5).map(|_| Ok(refused(UNRESOLVED))).collect());
    let heard = Heard::default();
    let started = tokio::time::Instant::now();

    let output = ran(&heard, &|| runner.run(&[])).await;

    assert_eq!(runner.seen().len(), 4, "the first run and three more");
    assert_eq!(heard.said().len(), 3);
    assert_eq!(started.elapsed(), FETCHING.iter().sum::<Duration>());
    let output = output.ok();
    assert_eq!(output.as_ref().map(Output::succeeded), Some(false));
    assert_eq!(
        output.map(|output| output.stderr),
        Some(format!("{UNRESOLVED}\n{TRIED}")),
        "the engine's own account is what is handed back, with how often it was tried"
    );
}

#[tokio::test(start_paused = true)]
async fn how_often_an_image_was_tried_is_said_where_the_engine_gave_its_account() {
    let printed = Output {
        status: Some(1),
        stdout: format!("{UNRESOLVED}\n"),
        stderr: "\n".to_owned(),
    };
    let runner = Sequenced::answering((0..4).map(|_| Ok(printed.clone())).collect());

    let output = ran(&Heard::default(), &|| runner.run(&[])).await.ok();

    assert_eq!(
        output.map(|output| (output.stdout, output.stderr)),
        Some((format!("{UNRESOLVED}\n{TRIED}"), "\n".to_owned()))
    );
}

/// A last try that fails for something else than the image is not one that failed to fetch it.
#[tokio::test(start_paused = true)]
async fn a_last_try_refused_for_good_is_handed_back_as_the_engine_answered_it() {
    let mut answers: Vec<_> = (0..3).map(|_| Ok(refused(UNRESOLVED))).collect();
    answers.push(Ok(refused("no space left on device")));
    let runner = Sequenced::answering(answers);

    let output = ran(&Heard::default(), &|| runner.run(&[])).await.ok();

    assert_eq!(
        output.map(|output| output.stderr).as_deref(),
        Some("no space left on device")
    );
}

#[tokio::test(start_paused = true)]
async fn the_rate_limit_and_an_unresolved_digest_each_keep_their_own_tries() {
    let runner = Sequenced::answering(vec![
        Ok(refused(UNRESOLVED)),
        Ok(refused(LIMITED)),
        Ok(refused(UNRESOLVED)),
        Ok(spoke("started")),
    ]);
    let heard = Heard::default();

    let output = ran(&heard, &|| runner.run(&[])).await;

    assert!(output.is_ok_and(|output| output.succeeded()));
    assert_eq!(runner.seen().len(), 4);
    assert_eq!(
        heard.said(),
        [
            "lemonfiber could not fetch an image pinned by its digest, so it waits 10 s and tries again (2 of 4)",
            "A registry refused an image for its rate limit, so lemonfiber waits 30 s and tries again (2 of 4)",
            "lemonfiber could not fetch an image pinned by its digest, so it waits 20 s and tries again (3 of 4)",
        ]
    );
}
