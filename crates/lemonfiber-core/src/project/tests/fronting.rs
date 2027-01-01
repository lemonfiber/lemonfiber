//! An egress guard's adapter running inside the guard it fronts.

use lemonfiber_manifest::container::Network;
use serde_norway::Value as Yaml;

use super::{carried, entry, ports, project, text};
use crate::test_support::{a_placed, an_installed};

/// An egress guard's adapter declaring `fronted` runs inside the guard it fronts, which
/// publishes its contract port, and starts once the guard is healthy.
#[test]
fn an_adapter_inside_the_guard_it_fronts_has_its_contract_port_published_by_that_guard() {
    let guard = lemonfiber_manifest::container::EGRESS_GUARD;
    let mut manifest = carried();
    manifest
        .services
        .retain(|service| !service.provides.iter().any(|named| named == guard));
    let tunnel = a_placed("tunnel", &[], None);
    let mut adapter = a_placed("tunnel-adapter", &[guard], Some(18998));
    adapter.reached = None;
    adapter.speaks = vec![format!("{guard}@1")];
    adapter.fronts = Some("tunnel".to_owned());
    adapter.fields.network = Some(Network {
        fronted: true,
        ..Network::default()
    });
    let project = project(&manifest, &[an_installed("vpn", vec![tunnel, adapter])]);
    let written = entry(&project, "tunnel-adapter");
    assert_eq!(text(&written, "network_mode"), "service:tunnel");
    assert_eq!(
        written
            .get("depends_on")
            .and_then(|on| on.get("tunnel"))
            .and_then(|tunnel| tunnel.get("condition"))
            .and_then(Yaml::as_str),
        Some("service_healthy")
    );
    assert!(ports(&written).is_empty());
    assert!(
        ports(&entry(&project, "tunnel"))
            .iter()
            .any(|one| *one == format!("{}::18998", super::super::entry::LOOPBACK))
    );
}
