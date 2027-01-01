//! An adapter running inside the egress guard it fronts.

use super::*;

/// An adapter runs inside the egress guard it fronts alone, answering a contract for it and
/// holding no privilege and no other network of its own.
#[test]
fn an_adapter_runs_inside_the_guard_it_fronts_and_holds_nothing_more() {
    let none = NONE;
    let fronted = Network {
        fronted: true,
        ..Network::default()
    };
    let both = Network {
        via: Some("network.egress-guard".to_owned()),
        fronted: true,
        ..Network::default()
    };
    let mut adapter = plain(&none);
    adapter.network = Some(&fronted);
    adapter.fronts = Some("wireguard");
    adapter.listens = Some(8080);
    adapter.reached.speaks = true;
    assert_eq!(wrong(&adapter), Vec::<String>::new());
    adapter.network = Some(&both);
    assert!(
        wrong(&adapter)
            .iter()
            .any(|said| said.contains("network: says both fronted and via"))
    );
    adapter.network = Some(&fronted);
    adapter.fronts = None;
    adapter.reached.speaks = false;
    adapter.shape = Some(Shape::EgressGuard);
    let said = wrong(&adapter);
    for what in ["fronts no service", "speaks no contract", "takes a shape"] {
        assert!(
            said.iter()
                .any(|one| one.contains(&format!("network.fronted: {what}"))),
            "{what}: {said:?}"
        );
    }
    let read: Result<Network, _> = toml::from_str("fronted = true");
    assert_eq!(read.ok(), Some(fronted));
}
