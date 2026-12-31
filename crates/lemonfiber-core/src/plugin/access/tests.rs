use lemonfiber_manifest::container::egressed::{Egress, Host, Opens};
use lemonfiber_manifest::container::{Network, Posture, Publish, Shape, UserMode};
use lemonfiber_plugin::{Bind, Manifest, Service};

use super::{common, gets, loses, Access, Common, Kind};
use crate::plugin::installed::Installed;

/// A service that gets at nothing beyond the ordinary.
const MANIFEST: &str = r#"
schema_version = 1

[plugin]
id          = "komga"
name        = "Komga"
version     = "1.2.0"
description = "Reads your comics on any browser"
without_it  = "Files on disk, no way to read them"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "komga"
name        = "Komga"
image       = "example.invalid/komga"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.11.0"
criticality = "important"
reaches     = ""
asks_for    = "nothing"
"#;

/// What installing the fixture settles, its one service changed first.
fn installed(change: impl FnOnce(&mut Service)) -> Installed {
    let mut manifest =
        Manifest::from_toml(MANIFEST).unwrap_or_else(|_| unreachable!("the fixture is a manifest"));
    let Some(service) = manifest.services.first_mut() else {
        unreachable!("the fixture has a service")
    };
    change(service);
    Installed::of(&manifest)
}

/// Each access by its kind and which one of it.
fn named(found: &[Access]) -> Vec<(&str, Option<&str>)> {
    found
        .iter()
        .map(|one| (one.kind.as_str(), one.to.as_deref()))
        .collect()
}

/// What an update from the fixture to the fixture with `change` adds, having checked that
/// the way back takes exactly that.
fn added(change: impl FnOnce(&mut Service)) -> Vec<Access> {
    let (was, would) = (installed(|_| {}), installed(change));
    let added = gets(Some(&was), &would);
    assert_eq!(loses(&would, &was), added);
    added
}

#[test]
fn an_update_that_changes_no_access_says_nothing() {
    let was = installed(|service| service.takes_data = true);
    let would = installed(|service| {
        service.takes_data = true;
        service.tag = "1.12.0".to_owned();
    });
    assert_eq!(gets(Some(&was), &would), Vec::new());
    assert_eq!(loses(&was, &would), Vec::new());
}

#[test]
fn a_library_mounted_read_only_is_read_and_one_mounted_whole_is_changed_too() {
    let read = added(|service| {
        service.takes_data = true;
        service.data_ro = true;
    });
    assert_eq!(named(&read), [("library-read", None)]);
    let whole = added(|service| service.takes_data = true);
    assert_eq!(
        named(&whole),
        [("library-read", None), ("library-change", None)]
    );
}

#[test]
fn a_library_that_becomes_writable_adds_only_that() {
    let was = installed(|service| {
        service.takes_data = true;
        service.data_ro = true;
    });
    let would = installed(|service| service.takes_data = true);
    assert_eq!(named(&gets(Some(&was), &would)), [("library-change", None)]);
    assert_eq!(loses(&was, &would), Vec::new());
}

#[test]
fn a_port_moved_to_the_household_adds_the_household_alone() {
    let was = installed(|service| {
        service.port = Some(25600);
        service.bind = Some(Bind::Loopback);
    });
    let would = installed(|service| {
        service.port = Some(25600);
        service.bind = Some(Bind::Lan);
    });
    let added = gets(Some(&was), &would);
    let kinds: Vec<&str> = added.iter().map(|one| one.kind.as_str()).collect();
    assert_eq!(kinds, ["household-port", "household-name"]);
    assert_eq!(loses(&was, &would), Vec::new());
}

#[test]
fn a_further_port_is_added() {
    let on = |service: &mut Service| {
        service.port = Some(25600);
        service.bind = Some(Bind::Loopback);
    };
    let was = installed(on);
    let would = installed(|service| {
        on(service);
        service.publish = vec![Publish {
            port: 25601,
            listens: None,
        }];
    });
    assert_eq!(
        named(&gets(Some(&was), &would)),
        [("machine-port", Some("25601"))]
    );
}

#[test]
fn a_service_that_reaches_the_internet_says_where_and_one_that_does_not_say_is_named() {
    let told = added(|service| service.reaches = Some("api.example.invalid".to_owned()));
    assert_eq!(named(&told), [("internet", Some("api.example.invalid"))]);
    let silent = added(|service| {
        service.reaches = None;
        service.asks_for = None;
    });
    assert_eq!(named(&silent), [("internet", None)]);
}

#[test]
fn a_destination_that_moves_is_added_and_the_internet_is_not_lost() {
    let was = installed(|service| service.reaches = Some("one.example.invalid".to_owned()));
    let would = installed(|service| service.reaches = Some("two.example.invalid".to_owned()));
    let added = gets(Some(&was), &would);
    assert_eq!(named(&added), [("internet", Some("two.example.invalid"))]);
    let before: Vec<Option<&str>> = added.iter().map(|one| one.before.as_deref()).collect();
    assert_eq!(before, [Some("one.example.invalid")]);
    assert_eq!(loses(&was, &would), Vec::new());
}

#[test]
fn a_port_traded_for_another_is_said_both_ways() {
    let on = |port: u16| {
        installed(|service| {
            service.port = Some(port);
            service.bind = Some(Bind::Loopback);
        })
    };
    let (was, would) = (on(25600), on(25601));
    assert_eq!(
        named(&gets(Some(&was), &would)),
        [("machine-port", Some("25601"))]
    );
    assert_eq!(
        named(&loses(&was, &would)),
        [("machine-port", Some("25600"))]
    );
}

#[test]
fn a_fence_taken_away_opens_the_household_and_one_put_up_closes_it() {
    let fenced = installed(|service| {
        service.network = Some(Network {
            fenced: true,
            ..Network::default()
        });
    });
    let open = installed(|_| {});
    assert_eq!(
        named(&gets(Some(&fenced), &open)),
        [("household-devices", None)]
    );
    assert_eq!(named(&loses(&open, &fenced)), [("household-devices", None)]);
}

#[test]
fn a_service_held_inside_the_stack_reaches_no_internet() {
    let inside = installed(|service| {
        service.reaches = Some("api.example.invalid".to_owned());
        service.network = Some(Network {
            internal: true,
            ..Network::default()
        });
    });
    assert_eq!(gets(None, &inside), Vec::new());
}

#[test]
fn the_network_of_another_service_is_added() {
    let added = gets(
        Some(&installed(|_| {})),
        &installed(|service| {
            service.network = Some(Network {
                via: Some("network.egress-guard".to_owned()),
                ..Network::default()
            });
        }),
    );
    assert_eq!(
        named(&added),
        [("capability-network", Some("network.egress-guard"))]
    );
}

#[test]
fn every_privileged_shape_adds_everything_it_gives() {
    for shape in Shape::ALL {
        let added = added(|service| service.shape = Some(shape));
        let given: Vec<&str> = shape
            .grants()
            .iter()
            .chain(shape.devices())
            .copied()
            .collect();
        let named: Vec<&str> = added.iter().filter_map(|one| one.to.as_deref()).collect();
        assert_eq!(named, given, "{}", shape.name());
        assert_eq!(
            added.iter().any(|one| one.kind == "device-group"),
            shape.grouped()
        );
    }
}

#[test]
fn a_looser_hold_is_added_on_an_update_and_is_ordinary_on_an_install() {
    let tight = installed(|service| {
        service.posture = Posture::Confined;
        service.user_mode = Some(UserMode::Uid);
    });
    let loose = installed(|_| {});
    assert_eq!(
        named(&gets(Some(&tight), &loose)),
        [("rights", None), ("image-user", None)]
    );
    assert_eq!(gets(None, &loose), Vec::new());
}

#[test]
fn a_service_an_update_brings_is_said_as_an_install_says_it() {
    let was = installed(|_| {});
    let mut would = installed(|_| {});
    let mut second = installed(|service| {
        service.id = "komga-sidecar".to_owned();
        service.takes_data = true;
    });
    let alone = gets(None, &second);
    would.services.append(&mut second.services);
    assert_eq!(gets(Some(&was), &would), alone);
    assert_eq!(loses(&would, &was), alone);
    assert!(alone.iter().all(|one| one.service == "komga-sidecar"));
}

#[test]
fn a_host_reached_while_a_feature_is_on_names_the_feature() {
    let host = |named: &str| Host {
        host: named.to_owned(),
        read_from: vec!["src/index.ts:1".to_owned()],
    };
    let would = installed(|service| {
        service.egress = Some(Egress {
            hosts: vec![host("api.example.invalid")],
            opens: vec![Opens {
                name: "Screenshots".to_owned(),
                hosts: vec![host("shots.example.invalid")],
                settings: Vec::new(),
                plex_link: None,
            }],
            read_at: None,
        });
    });
    let found = gets(None, &would);
    let hosts: Vec<(Option<&str>, Option<&str>)> = found
        .iter()
        .map(|one| (one.to.as_deref(), one.while_on.as_deref()))
        .collect();
    assert_eq!(
        hosts,
        [
            (Some("api.example.invalid"), None),
            (Some("shots.example.invalid"), Some("Screenshots")),
        ]
    );
}

#[test]
fn the_schema_lists_every_known_kind_and_leaves_the_kind_open() {
    let schema = schemars::schema_for!(Access);
    let kind = schema
        .as_value()
        .pointer("/properties/kind")
        .cloned()
        .unwrap_or_default();
    assert_eq!(kind.get("examples"), Some(&serde_json::json!(Kind::KNOWN)));
    assert_eq!(kind.get("enum"), None);
}

/// The fixture's service and a sidecar changed by `change`.
fn two(change: impl FnOnce(&mut Service)) -> Installed {
    let mut both = installed(|_| {});
    let mut second = installed(|service| {
        service.id = "komga-sidecar".to_owned();
        change(service);
    });
    both.services.append(&mut second.services);
    both
}

#[test]
fn an_install_says_once_who_reaches_the_home_and_who_starts_as_the_image_chooses() {
    let plugin = two(|service| service.user_mode = Some(UserMode::Uid));
    let one = |kind: Kind, services: &[&str], said: &str| Common {
        kind: kind.name().to_owned(),
        services: services.iter().map(|&service| service.to_owned()).collect(),
        said: said.to_owned(),
    };
    assert_eq!(
        common(None, &plugin),
        [
            one(
                Kind::HouseholdDevices,
                &["komga", "komga-sidecar"],
                "can reach the other devices in your home",
            ),
            one(
                Kind::ImageUser,
                &["komga"],
                "can start as a user the image chooses, which can be root",
            ),
        ]
    );
}

#[test]
fn a_plugin_none_of_whose_services_gets_at_either_says_neither() {
    let held = installed(|service| {
        service.user_mode = Some(UserMode::Uid);
        service.network = Some(Network {
            fenced: true,
            ..Network::default()
        });
    });
    assert_eq!(common(None, &held), Vec::new());
}

#[test]
fn an_update_says_it_only_of_a_service_it_brings() {
    let was = installed(|_| {});
    assert_eq!(common(Some(&was), &was), Vec::new());
    let brought = common(Some(&was), &two(|_| {}));
    assert_eq!(brought.len(), 2);
    assert!(brought.iter().all(|one| one.services == ["komga-sidecar"]));
}
