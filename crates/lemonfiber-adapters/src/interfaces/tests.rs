use std::net::{IpAddr, Ipv4Addr};

use lemonfiber_ports::network::Interfaces as _;

use super::Own;

#[tokio::test]
async fn this_machine_holds_its_loopback_and_no_address_kept_for_documentation() {
    let held = Own.held().await;
    assert!(held.contains(&IpAddr::V4(Ipv4Addr::LOCALHOST)), "{held:?}");
    assert!(!held.contains(&IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1))));
}
