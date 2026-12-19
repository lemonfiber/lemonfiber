//! An ask for a capability that awaits its bundled declarer, while nothing installed claims it.

use super::{carried, project};
use crate::test_support::{a_placed, an_installed};

#[test]
fn a_plugin_services_ask_nothing_fills_for_a_capability_awaiting_its_declarer_joins_no_network() {
    let mut asker = a_placed("prowlarr", &[], None);
    asker.asks = vec![crate::plugin::Asking {
        native: None,
        capability: "indexer.source".to_owned(),
        each: true,
        files: None,
        media_types: Vec::new(),
    }];
    let asking = project(&carried(), &[an_installed("prowlarr", vec![asker])]);

    assert!(
        !asking
            .topology
            .networks
            .keys()
            .any(|name| name.contains("indexer.source")),
        "{:?}",
        asking.topology.networks.keys()
    );
    let unasking = project(
        &carried(),
        &[an_installed(
            "prowlarr",
            vec![a_placed("prowlarr", &[], None)],
        )],
    );
    assert_eq!(
        asking.topology.placed.get("prowlarr"),
        unasking.topology.placed.get("prowlarr")
    );
    assert_eq!(asking.topology.networks, unasking.topology.networks);
}
