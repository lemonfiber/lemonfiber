use super::super::{generated, Project, Reading};
use super::{carried, entry, ports};
use crate::wiring::Chosen;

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
