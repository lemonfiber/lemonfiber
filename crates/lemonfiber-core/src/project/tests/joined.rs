use super::{carried, entry, ports, project, sequence};
use crate::plugin::Installed;
use crate::test_support::{a_placed, an_installed};

fn trackarr() -> Installed {
    let mut app = a_placed("trackarr", &[], Some(3000));
    app.fields.joins = vec!["trackarr-postgres".to_owned(), "trackarr-redis".to_owned()];
    let mut tracker = a_placed("trackarr-tracker", &[], Some(3001));
    tracker.fields.joins = vec!["trackarr-redis".to_owned()];
    an_installed(
        "trackarr",
        vec![
            app,
            tracker,
            a_placed("trackarr-postgres", &[], None),
            a_placed("trackarr-redis", &[], None),
        ],
    )
}

#[test]
fn every_service_declaring_joins_and_every_sibling_named_share_one_network_of_the_plugin() {
    let project = project(&carried(), &[trackarr()]);
    let network = project.topology.networks.get("joins__trackarr");

    assert!(network.is_some_and(|network| network.internal && !network.masquerade));
    for member in [
        "trackarr",
        "trackarr-tracker",
        "trackarr-postgres",
        "trackarr-redis",
    ] {
        assert!(
            sequence(&entry(&project, member), "networks").contains(&"joins__trackarr".to_owned()),
            "{member}"
        );
    }
    for outside in ["jellyfin", "qbittorrent"] {
        assert!(
            !project.topology.beside(outside).contains("trackarr-redis"),
            "{outside}"
        );
    }
}

#[test]
fn a_joined_sibling_publishes_nothing_and_is_on_its_plugins_network_alone() {
    let project = project(&carried(), &[trackarr()]);
    for sibling in ["trackarr-postgres", "trackarr-redis"] {
        let entry = entry(&project, sibling);
        assert_eq!(
            sequence(&entry, "networks"),
            ["joins__trackarr"],
            "{sibling}"
        );
        assert!(ports(&entry).is_empty(), "{sibling}");
        assert!(
            !project
                .topology
                .networks
                .contains_key(&format!("own__{sibling}")),
            "{sibling}"
        );
        assert!(
            !project
                .topology
                .placed
                .contains_key(&crate::fence::of(sibling)),
            "{sibling}"
        );
    }
    assert!(project.topology.networks.contains_key("own__trackarr"));
}
