use lemonfiber_core::model::{Waiting, Wanted};

#[test]
fn each_service_held_back_is_named_with_everything_it_waits_for_and_never_a_value() {
    let held = [
        Waiting {
            service: "tunnel".to_owned(),
            wants: vec![
                Wanted::Setting {
                    setting: "guard:account".to_owned(),
                    choices: None,
                    description: None,
                },
                Wanted::Setting {
                    setting: "guard:vpn-type".to_owned(),
                    choices: Some(vec!["wireguard".to_owned(), "openvpn".to_owned()]),
                    description: Some("The protocol the tunnel speaks.".to_owned()),
                },
                Wanted::Setting {
                    setting: "guard:forwarding".to_owned(),
                    choices: Some(Vec::new()),
                    description: None,
                },
                Wanted::Secret {
                    secret: "guard:wireguard-key".to_owned(),
                },
            ],
        },
        Waiting {
            service: "torrents".to_owned(),
            wants: vec![Wanted::Service {
                service: "tunnel".to_owned(),
            }],
        },
    ];
    assert_eq!(
        super::waiting(&held).text(),
        "\nHeld back until you give what they need to start:\n\
         \x20 tunnel waits for the setting guard:account; the setting guard:vpn-type, one of \
         wireguard, openvpn; the setting guard:forwarding, which has no choice until the \
         settings it depends on change; the secret guard:wireguard-key\n\
         \x20   guard:vpn-type: The protocol the tunnel speaks.\n\
         \x20 torrents waits for tunnel, which it runs through\n\
         Give a setting with lemonfiber settings set <setting>=<value>.\n\
         Give a secret with lemonfiber settings secret <secret>."
    );
    assert_eq!(super::waiting(&[]).text(), "");
    let secret = [Waiting {
        service: "tunnel".to_owned(),
        wants: vec![Wanted::Secret {
            secret: "guard:wireguard-key".to_owned(),
        }],
    }];
    assert_eq!(
        super::waiting(&secret).text(),
        "\nHeld back until you give what they need to start:\n\
         \x20 tunnel waits for the secret guard:wireguard-key\n\
         Give a secret with lemonfiber settings secret <secret>."
    );
}

#[test]
fn a_service_held_back_beside_another_names_the_one_it_runs_beside() {
    let held = [Waiting {
        service: "tracker".to_owned(),
        wants: vec![Wanted::Beside {
            service: "tracking".to_owned(),
        }],
    }];
    assert_eq!(
        super::waiting(&held).text(),
        "\nHeld back until you give what they need to start:\n\
         \x20 tracker waits for tracking, which it runs beside"
    );
}

#[test]
fn a_service_with_no_one_guard_names_what_can_be_chosen_and_the_command() {
    let held = |candidates: &[&str]| {
        super::waiting(&[Waiting {
            service: "client".to_owned(),
            wants: vec![Wanted::Guard {
                capability: "network.egress-guard".to_owned(),
                candidates: candidates.iter().map(|one| (*one).to_owned()).collect(),
            }],
        }])
        .text()
    };
    let choosing = "Choose a guard with lemonfiber wiring fill <capability> <service>.";

    let two = held(&["other", "tunnel"]);
    assert!(
        two.contains("other and tunnel fill network.egress-guard"),
        "{two}"
    );
    assert!(two.contains(choosing), "{two}");

    let none = held(&[]);
    assert!(
        none.contains("nothing here fills network.egress-guard"),
        "{none}"
    );
    assert!(!none.contains(choosing), "{none}");
}

#[test]
fn a_start_names_each_service_it_holds_back_the_way_status_does() {
    let report = lemonfiber_core::model::LifecycleReport {
        status: Some(0),
        waiting: vec![Waiting {
            service: "tunnel".to_owned(),
            wants: vec![Wanted::Secret {
                secret: "guard:wireguard-key".to_owned(),
            }],
        }],
        ..crate::render::fixtures::a_lifecycle(
            "up",
            crate::render::fixtures::a_plan("media", Vec::new()),
        )
    };
    let text = crate::render::stack::lifecycle(&report).text();
    assert!(
        text.contains("Held back until you give what they need to start:")
            && text.contains("tunnel waits for the secret guard:wireguard-key"),
        "{text}"
    );
}
