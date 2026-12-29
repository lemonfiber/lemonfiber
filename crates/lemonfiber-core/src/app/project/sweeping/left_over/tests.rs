use std::collections::{BTreeMap, BTreeSet};

use lemonfiber_fixtures::support::Reporting;

use super::{meeting, of, passes, stood_on};
use crate::ports::docker::{Container, Engine, Health, Lifecycle, Network, Shape};
use crate::topology::{Placed, Topology};

/// The containers of `services`, as an engine lists them.
async fn containers(services: &[&str]) -> Vec<Container> {
    Reporting::holding(services, Lifecycle::Exited, Health::None)
        .list("lemonfiber")
        .await
        .unwrap_or_default()
}

/// Only what the project places nowhere, itself or as what lemonfiber writes beside a
/// service, and the overlay does not declare is left over, whether it runs or not.
#[tokio::test]
async fn only_what_nothing_declares_is_left_over() {
    let ctx = crate::test_support::a_context().build();
    let topology = Topology {
        placed: BTreeMap::from([("seerr".to_owned(), Placed::Nowhere)]),
        ..Topology::default()
    };
    let mut held = containers(&[
        "seerr",
        "seerr-egress",
        "seerr-fence",
        "theirs",
        "readarr",
        "elsewhere",
        "once",
    ])
    .await;
    for container in &mut held {
        if container.service == "elsewhere" {
            "another".clone_into(&mut container.project);
        }
        container.one_off = container.service == "once";
    }

    let left: Vec<&str> = of(&ctx, &held, &topology, &["theirs".to_owned()])
        .into_iter()
        .map(|container| container.service.as_str())
        .collect();

    assert_eq!(left, ["readarr"]);
}

#[tokio::test]
async fn only_the_pass_service_on_an_image_of_lemonfibers_own_is_one_a_start_takes_away() {
    let held = containers(&["pass", "readarr"]).await;
    let published = BTreeSet::from(["image-pass".to_owned(), "image-readarr".to_owned()]);

    let ours: Vec<bool> = held.iter().map(|one| passes(one, &published)).collect();

    assert_eq!(ours, [true, false]);
    assert!(!held.iter().any(|one| passes(one, &BTreeSet::new())));
}

#[test]
fn two_blocks_meet_where_either_holds_an_address_of_the_other() {
    let block = |last: u8, prefix: u8| (std::net::Ipv4Addr::new(10, 80, 0, last), prefix);

    assert!(meeting(block(0, 24), block(8, 29)));
    assert!(meeting(block(8, 29), block(0, 24)));
    assert!(meeting(block(0, 0), block(8, 29)));
    assert!(!meeting(block(0, 29), block(8, 29)));
}

/// Only a container that runs keeps the network it is on.
#[tokio::test]
async fn a_network_is_stood_on_only_by_a_container_that_runs() {
    let network = Network {
        name: "lemonfiber_old".to_owned(),
        declared: "old".to_owned(),
        id: "old-0".to_owned(),
        shape: Shape::default(),
        gateway: None,
        six: false,
    };
    let mut held = containers(&["readarr"]).await;
    let mut stands = |lifecycle| {
        for container in &mut held {
            container.lifecycle = lifecycle;
            container.networks = vec![network.name.clone()];
        }
        let held: Vec<&Container> = held.iter().collect();
        stood_on(&network, &held, &Topology::default())
    };

    assert!(stands(Lifecycle::Running));
    assert!(!stands(Lifecycle::Exited));
}
