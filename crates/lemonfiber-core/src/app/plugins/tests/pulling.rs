//! An install whose start a registry keeps failing an image for: run again a bounded
//! number of times, each wait said, then refused with what the engine said.

use super::proving::beneath;
use super::*;

/// A start a registry refuses an image for, for its rate limit, is waited out three times
/// more with each wait said, and still refused it is the install's refusal with the
/// registry's own code beneath it, nothing installed.
#[tokio::test(start_paused = true)]
async fn an_install_whose_start_a_registry_keeps_refusing_for_its_rate_limit_says_so_beneath() {
    let limited = "error from registry: retry-after: 871.419µs, allowed: 44000/minute";
    let runner = lemonfiber_fixtures::support::Keyed::answering(
        vec![("up", Ok(lemonfiber_fixtures::support::refused(limited)))],
        Ok(spoke("")),
    );
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let mut ctx = proving("throttled", runner.clone(), answering(200));
    ctx.narrator = heard.clone();

    let refused = installing(&ctx, &source("throttled", PROVING)).await;

    assert_eq!(
        beneath(refused),
        ("PLUGIN-9".to_owned(), "LIFE-16".to_owned())
    );
    assert_eq!(
        runner
            .seen()
            .iter()
            .filter(|argv| argv.iter().any(|word| word == "up"))
            .count(),
        4,
        "the first start and three more"
    );
    assert_eq!(heard.said().len(), 3, "{:?}", heard.said());
}

/// A start whose image pinned by its digest a registry keeps timing out for is tried three
/// times more with each wait said, and still not fetched it is the install's refusal carrying
/// the engine's own account, nothing installed.
#[tokio::test(start_paused = true)]
async fn an_install_whose_start_a_registry_keeps_timing_out_for_says_what_the_engine_said() {
    let unreached = " Image lscr.io/linuxserver/radarr@sha256:77dff080a4596fc5d13ed3af0753aa34747d7b600b8d7b831b6f5bb9e1cbeb9b Error failed to copy: httpReadSeeker: failed open: failed to do request: Get \"https://lscr.io/v2/linuxserver/radarr/manifests/sha256:77dff080a4596fc5d13ed3af0753aa34747d7b600b8d7b831b6f5bb9e1cbeb9b\": net/http: TLS handshake timeout";
    let runner = lemonfiber_fixtures::support::Keyed::answering(
        vec![("up", Ok(lemonfiber_fixtures::support::refused(unreached)))],
        Ok(spoke("")),
    );
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let mut ctx = proving("unreached", runner.clone(), answering(200));
    ctx.narrator = heard.clone();

    let refused = installing(&ctx, &source("unreached", PROVING)).await.err();

    assert_eq!(
        refused
            .as_ref()
            .map(|problem| problem.code.to_string())
            .as_deref(),
        Some("PLUGIN-9")
    );
    assert_eq!(
        refused.and_then(|problem| problem.detail),
        Some(format!(
            "{}\nlemonfiber tried 4 times to fetch an image pinned by its digest",
            unreached.trim()
        ))
    );
    assert_eq!(
        runner
            .seen()
            .iter()
            .filter(|argv| argv.iter().any(|word| word == "up"))
            .count(),
        4,
        "the first start and three more"
    );
    assert_eq!(heard.said().len(), 3, "{:?}", heard.said());
}

/// A start whose image pinned by its digest a registry keeps failing to resolve is tried
/// three times more with each wait said, and still unresolved it is the install's refusal
/// carrying the engine's own account, nothing installed.
#[tokio::test(start_paused = true)]
async fn an_install_whose_start_a_registry_keeps_failing_to_resolve_says_what_the_engine_said() {
    let unresolved = "Error response from daemon: failed to resolve reference \"lscr.io/linuxserver/lidarr@sha256:d5d36bde027db0f0a220998405133b91f2e0bb72126a581677457c05a251d6e4\": not found";
    let runner = lemonfiber_fixtures::support::Keyed::answering(
        vec![("up", Ok(lemonfiber_fixtures::support::refused(unresolved)))],
        Ok(spoke("")),
    );
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let mut ctx = proving("unresolved", runner.clone(), answering(200));
    ctx.narrator = heard.clone();

    let refused = installing(&ctx, &source("unresolved", PROVING)).await.err();

    assert_eq!(
        refused
            .as_ref()
            .map(|problem| problem.code.to_string())
            .as_deref(),
        Some("PLUGIN-9")
    );
    assert_eq!(
        refused.and_then(|problem| problem.detail),
        Some(format!(
            "{unresolved}\nlemonfiber tried 4 times to fetch an image pinned by its digest"
        ))
    );
    assert_eq!(
        runner
            .seen()
            .iter()
            .filter(|argv| argv.iter().any(|word| word == "up"))
            .count(),
        4,
        "the first start and three more"
    );
    assert_eq!(heard.said().len(), 3, "{:?}", heard.said());
}
