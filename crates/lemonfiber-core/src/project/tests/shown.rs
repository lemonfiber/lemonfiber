//! What the dashboard asks whether it is up, on networks it shares with it.

use std::collections::{BTreeMap, BTreeSet};

use super::super::{generated, Project, Reading};
use super::{carried, project};
use crate::app::showing::panels::panels;
use crate::door::Place;
use crate::platform::Environment;
use crate::plugin::{Asking, Installed, Placed};
use crate::test_support::{a_placed, an_installed};
use crate::wiring::{Chosen, Fillers};

/// Every host the page of `installed` beside the carried stack asks whether it is up.
fn asked(installed: &[Installed]) -> BTreeSet<String> {
    let manifest = carried();
    let fillers = Fillers::of(&manifest, installed, &Chosen::default(), None);
    let place = Place {
        named: None,
        recorded: None,
        domain: None,
        environment: Environment::LinuxNative,
    };
    panels(
        &manifest.services,
        installed,
        &fillers,
        &place,
        "",
        None,
        &BTreeSet::new(),
    )
    .hosts
    .into_iter()
    .collect()
}

/// `page` and every service it reaches by name.
fn reached(project: &Project, page: &str) -> BTreeSet<String> {
    let root = project.topology.namespace(page).unwrap_or(page);
    let mut reached = project.topology.beside(root);
    reached.insert(page.to_owned());
    reached
}

#[test]
fn the_dashboard_reaches_every_host_its_page_asks_whether_it_is_up() {
    for installed in [Vec::new(), crate::test_support::adapted::installed_parts()] {
        let asked = asked(&installed);
        let reached = reached(&project(&carried(), &installed), "homepage");

        assert!(asked.len() > 1, "{asked:?}");
        assert!(
            asked.is_subset(&reached),
            "asked and not reached: {:?}",
            asked.difference(&reached).collect::<Vec<_>>()
        );
    }
}

/// The dashboard `board` draws, behind the adapter the core applies it through.
fn board() -> Installed {
    let mut adapter = a_placed("board-adapter", &["dashboard.show"], Some(18080));
    adapter.fronts = Some("board".to_owned());
    an_installed("board", vec![a_placed("board", &[], Some(3000)), adapter])
}

/// A service answering its health over HTTP, and asking the dashboard to show it.
fn shelf() -> Placed {
    let mut shelf = a_placed("shelf", &[], Some(8081));
    shelf.health = Some("/health".to_owned());
    shelf.asks = vec![Asking {
        native: None,
        capability: "dashboard.show".to_owned(),
        each: false,
        files: None,
        media_types: Vec::new(),
    }];
    shelf
}

/// Every network of `project` an ask of the dashboard gives, with the services placed on it.
fn asking(project: &Project) -> BTreeMap<&str, BTreeSet<&str>> {
    project
        .topology
        .networks
        .keys()
        .filter(|network| network.contains("__dashboard.show__"))
        .map(|network| {
            let on = project
                .topology
                .placed
                .iter()
                .filter(|(_, placed)| placed.on().is_some_and(|on| on.contains_key(network)))
                .map(|(id, _)| id.as_str())
                .collect();
            (network.as_str(), on)
        })
        .collect()
}

#[test]
fn each_network_the_page_asks_on_holds_it_and_one_service_alone() {
    let installed = crate::test_support::adapted::installed_parts();
    let project = project(&carried(), &installed);
    let root = |id: &'static str| project.topology.namespace(id).unwrap_or(id);
    let networks = asking(&project);

    assert!(networks.len() > 1, "{networks:?}");
    let mut met = BTreeSet::new();
    for (network, on) in &networks {
        assert_eq!(on.len(), 2, "{network}: {on:?}");
        assert!(on.contains(root("homepage")), "{network}: {on:?}");
        assert!(!on.contains(root("homepage-adapter")), "{network}: {on:?}");
        for service in on.iter().filter(|id| **id != root("homepage")) {
            assert!(met.insert(*service), "{service} is on two of them");
        }
    }
}

#[test]
fn every_service_the_page_asks_shares_a_network_with_it_and_no_other_but_one_that_asks_it() {
    let http = |id: &str, port: Option<u16>| {
        let mut placed = a_placed(id, &[], port);
        placed.health = Some("/health".to_owned());
        placed
    };
    let mut hidden = http("cellar", Some(8083));
    hidden.hidden = true;
    let mut unopened = http("attic", None);
    unopened.listens = Some(8084);
    let mut asking_unchecked = shelf();
    asking_unchecked.service = "shed".to_owned();
    asking_unchecked.health = None;
    let rooms = vec![
        shelf(),
        http("lamp", Some(8082)),
        hidden,
        unopened,
        a_placed("porch", &[], Some(8085)),
        asking_unchecked,
    ];
    let project = generated(
        &carried(),
        &[board(), an_installed("rooms", rooms)],
        &Chosen::read(Some("dashboard.show=board-adapter")),
        &Reading::bare(),
    );
    let page = reached(&project, "board");
    let adapter = reached(&project, "board-adapter");

    for (service, joined) in [
        ("shelf", true),
        ("lamp", true),
        ("shed", true),
        ("cellar", false),
        ("attic", false),
        ("porch", false),
    ] {
        assert_eq!(page.contains(service), joined, "{service}");
        assert!(!adapter.contains(service), "{service}");
    }
}
