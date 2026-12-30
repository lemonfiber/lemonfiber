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
                    shown: None,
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
            shown: None,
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
fn a_start_names_each_service_it_holds_back_the_way_status_does() {
    let report = lemonfiber_core::model::LifecycleReport {
        status: Some(0),
        waiting: vec![Waiting {
            service: "tunnel".to_owned(),
            wants: vec![Wanted::Secret {
                secret: "guard:wireguard-key".to_owned(),
                shown: None,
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

#[test]
fn a_code_is_said_with_where_it_is_shown() {
    let held = [Waiting {
        service: "library".to_owned(),
        wants: vec![Wanted::Secret {
            secret: "library:claim-code".to_owned(),
            shown: Some("The code the account shows".to_owned()),
        }],
    }];
    let said = super::waiting(&held).text();
    assert!(
        said.contains("\n    library:claim-code: The code the account shows\n"),
        "{said}"
    );
}
