use lemonfiber_manifest::container::Checked;
use serde_norway::Value as Yaml;

use super::super::profiled::started_together;
use super::super::WAITING;
use super::{carried, entry, ports, project, sequence, text};
use crate::plugin::Installed;
use crate::test_support::{a_placed, an_installed};

fn trackarr() -> Installed {
    let mut app = a_placed("trackarr", &[], Some(3000));
    app.fields.joins = vec!["trackarr-postgres".to_owned(), "trackarr-redis".to_owned()];
    let mut tracker = a_placed("trackarr-tracker", &[], Some(3001));
    tracker.fields.joins = vec!["trackarr-redis".to_owned()];
    an_installed(
        "trackarr",
        vec![
            app,
            tracker,
            a_placed("trackarr-postgres", &[], None),
            a_placed("trackarr-redis", &[], None),
        ],
    )
}

#[test]
fn every_service_declaring_joins_and_every_sibling_named_share_one_network_of_the_plugin() {
    let project = project(&carried(), &[trackarr()]);
    let network = project.topology.networks.get("joins__trackarr");

    assert!(network.is_some_and(|network| network.internal && !network.masquerade));
    for member in [
        "trackarr",
        "trackarr-tracker",
        "trackarr-postgres",
        "trackarr-redis",
    ] {
        assert!(
            sequence(&entry(&project, member), "networks").contains(&"joins__trackarr".to_owned()),
            "{member}"
        );
    }
    for outside in ["jellyfin", "qbittorrent"] {
        assert!(
            !project.topology.beside(outside).contains("trackarr-redis"),
            "{outside}"
        );
    }
}

#[test]
fn a_joined_sibling_publishes_nothing_and_is_on_its_plugins_network_alone() {
    let project = project(&carried(), &[trackarr()]);
    for sibling in ["trackarr-postgres", "trackarr-redis"] {
        let entry = entry(&project, sibling);
        assert_eq!(
            sequence(&entry, "networks"),
            ["joins__trackarr"],
            "{sibling}"
        );
        assert!(ports(&entry).is_empty(), "{sibling}");
        assert!(
            !project
                .topology
                .networks
                .contains_key(&format!("own__{sibling}")),
            "{sibling}"
        );
        assert!(
            !project
                .topology
                .placed
                .contains_key(&crate::fence::of(sibling)),
            "{sibling}"
        );
    }
    assert!(project.topology.networks.contains_key("own__trackarr"));
}

/// The fixture's plugin, its database told up by a command.
fn checked_trackarr() -> Installed {
    let mut installed = trackarr();
    for placed in &mut installed.services {
        if placed.service == "trackarr-postgres" {
            placed.fields.checked = Some(Checked {
                command: vec![
                    "pg_isready".to_owned(),
                    "-U".to_owned(),
                    "trackarr".to_owned(),
                ],
                start_s: 120,
            });
        }
    }
    installed
}

fn waiting(entry: &Yaml, on: &str) -> Option<(String, Option<bool>)> {
    let waiting = entry.get("depends_on")?.get(on)?;
    Some((
        text(waiting, "condition"),
        waiting.get("restart").and_then(Yaml::as_bool),
    ))
}

#[test]
fn a_sibling_told_up_by_a_command_is_checked_by_the_engine_and_waited_on_by_whatever_joins_it() {
    let project = project(&carried(), &[checked_trackarr()]);
    let check = entry(&project, "trackarr-postgres")
        .get("healthcheck")
        .cloned()
        .unwrap_or_default();

    assert_eq!(
        sequence(&check, "test"),
        ["CMD", "pg_isready", "-U", "trackarr"]
    );
    assert_eq!(
        ["interval", "timeout", "start_period"].map(|key| text(&check, key)),
        ["2s", "5s", "120s"]
    );
    assert_eq!(check.get("retries").and_then(Yaml::as_u64), Some(3));
    assert_eq!(
        waiting(&entry(&project, "trackarr"), "trackarr-postgres"),
        Some(("service_healthy".to_owned(), Some(false)))
    );
    assert_eq!(
        waiting(&entry(&project, "trackarr-tracker"), "trackarr-postgres"),
        None,
        "the tracker joins only the cache"
    );
    for joiner in ["trackarr", "trackarr-tracker"] {
        assert_eq!(
            waiting(&entry(&project, joiner), "trackarr-redis"),
            None,
            "nothing tells the cache up but its container"
        );
    }
    assert!(entry(&project, "trackarr-redis")
        .get("healthcheck")
        .is_none());
}

#[test]
fn a_service_waits_on_no_sibling_written_outside_its_own_profile() {
    let mut installed = checked_trackarr();
    for placed in &mut installed.services {
        if placed.service == "trackarr-redis" {
            placed.fields.checked = Some(Checked {
                command: vec!["redis-cli".to_owned(), "ping".to_owned()],
                start_s: 60,
            });
        }
    }
    let reading = crate::plugin::Reading::bare();
    let mut units: Vec<_> = installed
        .services
        .iter()
        .map(|placed| crate::plugin::unit(&installed, placed, &reading))
        .collect();
    for unit in &mut units {
        if unit.id == "trackarr-postgres" {
            WAITING.clone_into(&mut unit.profile);
        }
    }
    started_together(&mut units);

    let waits = |id: &str| {
        units
            .iter()
            .find(|unit| unit.id == id)
            .map(|unit| unit.waits.clone())
    };
    assert_eq!(waits("trackarr"), Some(vec!["trackarr-redis".to_owned()]));
    assert_eq!(
        waits("trackarr-tracker"),
        Some(vec!["trackarr-redis".to_owned()])
    );
}
