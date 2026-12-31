use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use super::{Places, OF_ONE, PLACES};

#[test]
fn one_address_has_no_more_than_half_and_gives_back_what_it_leaves() {
    let places = Places::default();
    let (one, other) = (
        IpAddr::from([192, 0, 2, 1]),
        IpAddr::V6(Ipv4Addr::new(192, 0, 2, 2).to_ipv6_mapped()),
    );
    let mut held: Vec<_> = (0..OF_ONE).filter_map(|_| places.take(one)).collect();
    assert_eq!(held.len(), OF_ONE);
    assert!(places.take(one).is_none());
    held.extend((0..OF_ONE).filter_map(|_| places.take(other)));
    assert_eq!(held.len(), PLACES);
    assert!(places.take(IpAddr::from([192, 0, 2, 3])).is_none());

    held.truncate(1);
    assert!(places.take(one).is_some());
    held.clear();
    assert!(places.held().is_empty());
}

#[test]
fn one_ipv6_network_is_one_caller() {
    let places = Places::default();
    let at = |last: u16| IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 1, 0, 0, 0, last));
    let held: Vec<_> = (0..20).filter_map(|last| places.take(at(last))).collect();
    assert_eq!(held.len(), OF_ONE);
}
