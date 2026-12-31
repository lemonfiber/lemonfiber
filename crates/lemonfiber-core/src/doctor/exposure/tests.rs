use std::sync::Arc;

use lemonfiber_fixtures::support::Keyed;

use super::{ExposureCheck, Version, CHECK, LOOPBACK_REACHED};
use crate::doctor::{Category, Check, Verdict};
use crate::ports::docker::{Origin, Target};
use crate::test_support::spoke;

const LINUX: &str = r#"{"OperatingSystem":"Debian GNU/Linux 12","SecurityOptions":["name=seccomp"],"FirewallBackend":{"Driver":"iptables"}}"#;

const FIREWALLD: &str =
    r#"{"OperatingSystem":"Fedora Linux 42","FirewallBackend":{"Driver":"iptables+firewalld"}}"#;

fn here() -> Target {
    Target::at(
        "unix:///var/run/docker.sock",
        Origin::Context("default".to_owned()),
    )
}

/// How Docker's own engine of `version` answers.
fn dockers(version: &str) -> String {
    format!(r#"{{"Version":"{version}","Components":[{{"Name":"Engine"}},{{"Name":"runc"}}]}}"#)
}

/// What the check finds of an engine at `target` answering `version` and `info`, with
/// `alone` published on this machine alone.
async fn found(target: Target, (version, info): (&str, &str), alone: &[&str]) -> Verdict {
    let answers = vec![("version", Ok(spoke(version))), ("info", Ok(spoke(info)))];
    let runner = Keyed::answering(answers, Ok(spoke("")));
    let alone = alone.iter().map(|one| (*one).to_owned()).collect();
    let check = ExposureCheck::new(runner, target, alone);
    assert_eq!(check.category(), Category::Environment);
    let mut findings = check.run().await;
    let (Some(finding), true) = (findings.pop(), findings.is_empty()) else {
        unreachable!("the check finds one thing");
    };
    assert_eq!(finding.check, CHECK);
    let warned = check.warned().await.is_some();
    assert_eq!(warned, matches!(finding.verdict, Verdict::Warn(_)));
    finding.verdict
}

/// [`found`] of Docker's own engine of `version` here, with Sonarr on this machine alone.
async fn of(version: &str, info: &str) -> Verdict {
    found(here(), (&dockers(version), info), &["Sonarr"]).await
}

/// The warning names the version, the versions Docker names, each service and the release that
/// cures it, says what the other machine needs, and is worded as Docker's.
#[tokio::test]
async fn a_version_docker_names_is_warned_of_in_dockers_words() {
    let old = dockers("27.5.1");
    let verdict = found(here(), (&old, LINUX), &["Sonarr", "Radarr"]).await;
    let Verdict::Warn(problem) = verdict else {
        unreachable!("a version Docker names is a warning: {verdict:?}");
    };
    assert_eq!(problem.code, LOOPBACK_REACHED);
    assert!(problem
        .summary
        .contains("Docker 27.5.1 is a version Docker says may"));
    for part in [
        "Docker says that with versions before 28.0.0",
        "set up a route to this machine on purpose",
        "in the same local network",
        "not something found on this machine",
        "Published on this machine alone: Sonarr, Radarr.",
    ] {
        assert!(problem.meaning.contains(part), "{}", problem.meaning);
    }
    let remedy = problem.remedies.first();
    assert_eq!(
        remedy.map(|one| (one.action.as_str(), one.detail.as_deref())),
        Some((
            "Update Docker to 28.3.3 or later",
            Some("https://docs.docker.com/engine/network/port-publishing/")
        ))
    );
}

/// The later range is named with its fault and its page, where the engine works through
/// firewalld.
#[tokio::test]
async fn a_version_that_firewalld_opens_is_warned_of_only_where_the_engine_works_through_it() {
    let verdict = of("28.3.2", FIREWALLD).await;
    let Verdict::Warn(problem) = verdict else {
        unreachable!("a version Docker names is a warning: {verdict:?}");
    };
    assert!(problem.meaning.contains("28.2.0 up to 28.3.2"));
    assert!(problem.meaning.contains("CVE-2025-54388"));
    assert!((problem.remedies.first())
        .and_then(|one| one.detail.as_deref())
        .is_some_and(|page| page.ends_with("GHSA-x4rx-4gw3-53p4")));

    assert!(matches!(of("28.3.2", LINUX).await, Verdict::Pass { .. }));
    let unsaid = r#"{"OperatingSystem":"Fedora Linux 42"}"#;
    assert!(matches!(
        of("28.3.2", unsaid).await,
        Verdict::Skipped { .. }
    ));
}

/// A version is judged by its numbers whatever follows them, a pre-release before its release.
#[tokio::test]
async fn a_version_is_judged_by_its_numbers_and_a_pre_release_before_its_release() {
    for (version, warned) in [
        ("20.10.24+dfsg1", true),
        ("26.1.5-1~deb12u1", true),
        ("v27.5", true),
        ("28.0.0-rc.1", true),
        ("28.0.0", false),
        ("28.1.1", false),
        ("28.2.0-rc.2", false),
        ("28.2.0", true),
        ("28.3.2-1.fc42", true),
        ("28.3.3-rc.1", true),
        ("28.3.3", false),
        ("29.0.0-beta.1", false),
    ] {
        let verdict = of(version, FIREWALLD).await;
        assert_eq!(matches!(verdict, Verdict::Warn(_)), warned, "{version}");
        let skipped = matches!(verdict, Verdict::Skipped { .. });
        assert!(!skipped, "{version}");
    }
    for unread in ["", "dev", "0.0.0-dev", "28", "28.x.1"] {
        assert_eq!(Version::read(unread), None, "{unread}");
    }
}

/// Nothing is said of an engine Docker does not say it of, or that does not say enough of
/// itself.
#[tokio::test]
async fn nothing_is_said_where_dockers_words_do_not_hold_or_cannot_be_checked() {
    let old = dockers("27.5.1");
    let podman = r#"{"Version":"5.4.0","Components":[{"Name":"Podman Engine"}]}"#;
    let nameless = r#"{"Version":"27.5.1"}"#;
    let desktop = r#"{"OperatingSystem":"Docker Desktop"}"#;
    let rootless = r#"{"OperatingSystem":"Debian GNU/Linux 12","SecurityOptions":["name=seccomp","name=rootless"]}"#;
    let unread = dockers("dev");
    for (version, info) in [
        ("", LINUX),
        ("null", LINUX),
        (podman, LINUX),
        (nameless, LINUX),
        (unread.as_str(), LINUX),
        (old.as_str(), ""),
        (old.as_str(), "{}"),
        (old.as_str(), r#"{"OperatingSystem":""}"#),
        (old.as_str(), desktop),
        (old.as_str(), rootless),
    ] {
        let verdict = found(here(), (version, info), &["Sonarr"]).await;
        assert!(
            matches!(verdict, Verdict::Skipped { .. }),
            "{version} {info}: {verdict:?}"
        );
    }
    let named = Target::at(
        "unix:///Users/ana/.docker/run/docker.sock",
        Origin::Context("desktop-linux".to_owned()),
    );
    let verdict = found(named, (&old, LINUX), &["Sonarr"]).await;
    assert!(matches!(verdict, Verdict::Skipped { .. }), "{verdict:?}");
    let verdict = found(here(), (&old, LINUX), &[]).await;
    assert!(matches!(verdict, Verdict::Skipped { .. }), "{verdict:?}");
}
