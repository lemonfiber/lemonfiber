use lemonfiber_contract::capabilities::proxy::front;
use lemonfiber_manifest::Wiring;

use super::super::{generated, Project, Reading};
use super::{carried, entry, ports};
use crate::test_support::{a_placed, an_installed};
use crate::wiring::{Chosen, Fillers};

/// The port the proxy's own numbers are read at, on this machine's loopback alone.
const COUNTED: &str = "127.0.0.1::9180";

/// The stack this build carries, with `domain` recorded where there is one.
fn written(domain: Option<&str>) -> Project {
    let setting = |name: &str| {
        (name == lemonfiber_manifest::container::DOMAIN)
            .then(|| domain.map(str::to_owned))
            .flatten()
    };
    generated(
        &carried(),
        &[],
        &Chosen::read(None),
        &Reading {
            setting: &setting,
            ..Reading::bare()
        },
    )
}

#[test]
fn with_no_domain_recorded_the_proxy_publishes_no_port_of_its_own_to_the_household() {
    let project = written(None);

    assert_eq!(
        ports(&entry(&project, "caddy")),
        ["0.0.0.0:5055:5055", "0.0.0.0:3030:3030", COUNTED]
    );
    assert!(ports(&entry(&project, "seerr")).is_empty());
    let trackarr = entry(&project, "trackarr");
    assert!(trackarr.get("image").is_some(), "{trackarr:?}");
    assert!(ports(&trackarr).is_empty());
}

#[test]
fn with_a_domain_recorded_the_proxy_publishes_its_own_ports_beside_the_fronted_services() {
    for domain in ["home.example.org", "home.local"] {
        let project = written(Some(domain));

        assert_eq!(
            ports(&entry(&project, "caddy")),
            [
                "0.0.0.0:80:8080",
                "0.0.0.0:443:8443",
                "0.0.0.0:5055:5055",
                "0.0.0.0:3030:3030",
                COUNTED
            ],
            "{domain}"
        );
        assert!(ports(&entry(&project, "seerr")).is_empty(), "{domain}");
        assert!(ports(&entry(&project, "trackarr")).is_empty(), "{domain}");
    }
}

#[test]
fn a_domain_kept_for_examples_is_no_domain_recorded() {
    let project = written(Some("home.test"));

    assert_eq!(
        ports(&entry(&project, "caddy")),
        ["0.0.0.0:5055:5055", "0.0.0.0:3030:3030", COUNTED]
    );
}

/// With two proxies here, the one the stack chose goes on fronting what the household opens
/// until the operator chooses another, and a choice of one that is gone changes nothing.
#[test]
fn the_stacks_proxy_fronts_every_name_beside_another_until_that_one_is_chosen() {
    let mut manifest = carried();
    manifest.wirings.push(Wiring {
        by: "asker".to_owned(),
        asks: Some(front::CAPABILITY.to_owned()),
        each: false,
        filled_by: Some("caddy".to_owned()),
        to: None,
        why: Some("It is the stack's".to_owned()),
    });
    let mut shelf = a_placed("shelf", &[], None);
    shelf.reached = Some(crate::plugin::Reached::Household {
        port: 8081,
        hostname: "shelf".to_owned(),
        group: None,
    });
    let installed = [
        an_installed(
            "porter",
            vec![a_placed("porter", &[front::CAPABILITY], Some(18080))],
        ),
        an_installed("shelf", vec![shelf]),
    ];
    for (choice, proxy) in [
        (None, "caddy"),
        (Some("proxy.front=gone"), "caddy"),
        (Some("proxy.front=porter"), "porter"),
    ] {
        let chosen = Chosen::read(choice);
        let project = generated(&manifest, &installed, &chosen, &Reading::bare());

        assert!(
            project
                .topology
                .networks
                .contains_key(&format!("ask__shelf__proxy.front__{proxy}")),
            "{choice:?}: {:?}",
            project.topology.networks.keys().collect::<Vec<_>>()
        );
        assert_eq!(
            Fillers::of(&manifest, &installed, &chosen, None)
                .proxy()
                .map(|one| one.id.clone()),
            Some(proxy.to_owned()),
            "{choice:?}"
        );
    }
}
