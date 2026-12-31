use std::collections::{BTreeMap, BTreeSet};

use super::{Egressing, Written};
use crate::ports::service::RouteOut;
use crate::topology::{Placed, Topology};

/// A service on each of `networks`, with no fixed address.
fn on(networks: &[&str]) -> Placed {
    Placed::On(
        networks
            .iter()
            .map(|network| ((*network).to_owned(), None))
            .collect(),
    )
}

/// The names resolved for `seerr` to the gate, and none for anything else.
fn resolved(service: &str) -> &'static [&'static str] {
    if service == "seerr" {
        &["plex.tv"]
    } else {
        &[]
    }
}

#[test]
fn a_service_is_handed_its_egress_and_reaches_what_the_stack_names_for_it_directly() {
    let egressing = Egressing {
        unegressed: BTreeMap::new(),
        egresses: vec![Written {
            service: "seerr".to_owned(),
            id: "seerr-egress".to_owned(),
            carried: BTreeSet::from(["api.themoviedb.org".to_owned()]),
            handed: BTreeMap::new(),
        }],
        bare: Vec::new(),
        image: None,
    };
    let topology = Topology {
        guardless: Vec::new(),
        networks: BTreeMap::new(),
        placed: [
            ("seerr".to_owned(), on(&["egress", "front"])),
            ("seerr-egress".to_owned(), on(&["egress", "own"])),
            ("seerr-adapter".to_owned(), on(&["front"])),
            ("jellyfin".to_owned(), on(&["own__jellyfin"])),
            ("held".to_owned(), on(&["front"])),
            (
                "tunnelled".to_owned(),
                Placed::Inside("seerr-adapter".to_owned()),
            ),
            ("within".to_owned(), Placed::Inside("seerr".to_owned())),
            ("apart".to_owned(), Placed::Inside("jellyfin".to_owned())),
            ("nowhere".to_owned(), Placed::Nowhere),
        ]
        .into(),
    };
    let placed = |id: &str| match id {
        "held" => Placed::Nowhere,
        _ => topology.placed.get(id).cloned().unwrap_or(Placed::Nowhere),
    };

    let routes = egressing.routes(&topology, &placed, &resolved);

    assert_eq!(
        routes,
        BTreeMap::from([(
            "seerr".to_owned(),
            RouteOut {
                proxy: Some("http://seerr-egress:3128".to_owned()),
                carried: BTreeSet::from(["api.themoviedb.org".to_owned()]),
                direct: BTreeSet::from([
                    "plex.tv".to_owned(),
                    "seerr-adapter".to_owned(),
                    "seerr-egress".to_owned(),
                    "tunnelled".to_owned(),
                    "within".to_owned(),
                ]),
            }
        )])
    );
    assert!(topology.beside("tunnelled").is_empty());
    assert!(topology.beside("nowhere").is_empty());
}
