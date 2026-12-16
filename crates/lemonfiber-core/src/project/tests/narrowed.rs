use std::collections::BTreeMap;

use super::super::entry::{HOUSEHOLD, LOOPBACK};
use super::super::{generated, Project, Reading};
use super::{carried, entry, ports};
use crate::config::LAN_BIND_KEY;
use crate::wiring::Chosen;

fn written(bind: Option<&str>) -> Project {
    let operator = |key: &str| {
        (key == LAN_BIND_KEY)
            .then(|| bind.map(str::to_owned))
            .flatten()
    };
    generated(
        &carried(),
        &[],
        &Chosen::read(None),
        &Reading {
            operator: &operator,
            ..Reading::bare()
        },
    )
}

fn every_port(project: &Project) -> BTreeMap<String, Vec<String>> {
    let document: serde_norway::Value = serde_norway::from_str(&project.text).unwrap_or_default();
    document
        .get("services")
        .and_then(serde_norway::Value::as_mapping)
        .map(|services| {
            services
                .keys()
                .filter_map(serde_norway::Value::as_str)
                .map(|id| (id.to_owned(), ports(&entry(project, id))))
                .collect()
        })
        .unwrap_or_default()
}

fn household_moved_to(published: &[String], on: &[&str]) -> Vec<String> {
    published
        .iter()
        .flat_map(|port| {
            match port
                .strip_prefix(HOUSEHOLD)
                .and_then(|mapping| mapping.strip_prefix(':'))
            {
                Some(mapping) => on
                    .iter()
                    .map(|address| format!("{address}:{mapping}"))
                    .collect(),
                None => vec![port.clone()],
            }
        })
        .collect()
}

#[test]
fn a_household_tier_narrowed_to_one_address_is_published_there_and_on_loopback() {
    let open = every_port(&written(None));
    assert!(
        open.values()
            .flatten()
            .any(|port| port.starts_with(HOUSEHOLD)),
        "the stack publishes no household port, so this checks nothing: {open:?}"
    );
    for bind in ["192.0.2.7", "127.0.0.2"] {
        let expected: BTreeMap<String, Vec<String>> = open
            .iter()
            .map(|(id, published)| (id.clone(), household_moved_to(published, &[bind, LOOPBACK])))
            .collect();

        assert_eq!(every_port(&written(Some(bind))), expected, "{bind}");
    }
}

#[test]
fn a_household_tier_on_every_interface_or_on_loopback_is_published_once() {
    let open = every_port(&written(None));
    for bind in ["", "0.0.0.0", " 0.0.0.0 "] {
        assert_eq!(every_port(&written(Some(bind))), open, "{bind:?}");
    }
    let expected: BTreeMap<String, Vec<String>> = open
        .iter()
        .map(|(id, published)| (id.clone(), household_moved_to(published, &[LOOPBACK])))
        .collect();

    assert_eq!(every_port(&written(Some(LOOPBACK))), expected);
}
