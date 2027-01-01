use lemonfiber_manifest::container::Checked;
use serde_norway::Value as Yaml;

use super::super::WAITING;
use super::super::profiled::started_together;
use super::{carried, entry, ports, project, sequence, text};
use crate::plugin::Installed;
use crate::test_support::{a_placed, an_installed};

fn tracklog() -> Installed {
    let mut app = a_placed("tracklog", &[], Some(3000));
    app.fields.joins = vec!["tracklog-postgres".to_owned(), "tracklog-redis".to_owned()];
    let mut tracker = a_placed("tracklog-tracker", &[], Some(3001));
    tracker.fields.joins = vec!["tracklog-redis".to_owned()];
    an_installed(
        "tracklog",
        vec![
            app,
            tracker,
            a_placed("tracklog-postgres", &[], None),
            a_placed("tracklog-redis", &[], None),
        ],
    )
}

#[test]
fn every_service_declaring_joins_and_every_sibling_named_share_one_network_of_the_plugin() {
    let project = project(&carried(), &[tracklog()]);
    let network = project.topology.networks.get("joins__tracklog");

    assert!(network.is_some_and(|network| network.internal && !network.masquerade));
    for member in [
        "tracklog",
        "tracklog-tracker",
        "tracklog-postgres",
        "tracklog-redis",
    ] {
        assert!(
            sequence(&entry(&project, member), "networks").contains(&"joins__tracklog".to_owned()),
            "{member}"
        );
    }
    for outside in ["jellyfin", "qbittorrent"] {
        assert!(
            !project.topology.beside(outside).contains("tracklog-redis"),
            "{outside}"
        );
    }
}

#[test]
fn a_joined_sibling_publishes_nothing_and_is_on_its_plugins_network_alone() {
    let project = project(&carried(), &[tracklog()]);
    for sibling in ["tracklog-postgres", "tracklog-redis"] {
        let entry = entry(&project, sibling);
        assert_eq!(
            sequence(&entry, "networks"),
            ["joins__tracklog"],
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
    assert!(project.topology.networks.contains_key("own__tracklog"));
}

/// The fixture's plugin, its database told up by a command.
fn checked_tracklog() -> Installed {
    let mut installed = tracklog();
    for placed in &mut installed.services {
        if placed.service == "tracklog-postgres" {
            placed.fields.checked = Some(Checked {
                command: vec![
                    "pg_isready".to_owned(),
                    "-U".to_owned(),
                    "tracklog".to_owned(),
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
    let project = project(&carried(), &[checked_tracklog()]);
    let check = entry(&project, "tracklog-postgres")
        .get("healthcheck")
        .cloned()
        .unwrap_or_default();

    assert_eq!(
        sequence(&check, "test"),
        ["CMD", "pg_isready", "-U", "tracklog"]
    );
    assert_eq!(
        ["interval", "timeout", "start_period"].map(|key| text(&check, key)),
        ["2s", "5s", "120s"]
    );
    assert_eq!(check.get("retries").and_then(Yaml::as_u64), Some(3));
    assert_eq!(
        waiting(&entry(&project, "tracklog"), "tracklog-postgres"),
        Some(("service_healthy".to_owned(), Some(false)))
    );
    assert_eq!(
        waiting(&entry(&project, "tracklog-tracker"), "tracklog-postgres"),
        None,
        "the tracker joins only the cache"
    );
    for joiner in ["tracklog", "tracklog-tracker"] {
        assert_eq!(
            waiting(&entry(&project, joiner), "tracklog-redis"),
            None,
            "nothing tells the cache up but its container"
        );
    }
    assert!(
        entry(&project, "tracklog-redis")
            .get("healthcheck")
            .is_none()
    );
}

#[test]
fn a_service_waits_on_no_sibling_written_outside_its_own_profile() {
    let mut installed = checked_tracklog();
    for placed in &mut installed.services {
        if placed.service == "tracklog-redis" {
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
        if unit.id == "tracklog-postgres" {
            unit.held = Some(WAITING);
        }
    }
    started_together(&mut units);

    let waits = |id: &str| {
        units
            .iter()
            .find(|unit| unit.id == id)
            .map(|unit| unit.waits.clone())
    };
    assert_eq!(waits("tracklog"), Some(vec!["tracklog-redis".to_owned()]));
    assert_eq!(
        waits("tracklog-tracker"),
        Some(vec!["tracklog-redis".to_owned()])
    );
}
