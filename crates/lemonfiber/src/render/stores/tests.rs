use lemonfiber_core::model::{
    Choosable, Owner, Reader, ReaderDefault, SecretFrom, SecretRead, SettingChange, SettingDefault,
    SettingMove, SettingRead, SettingsReport,
};

fn reader(service: &str, variable: &str, default: Option<&str>) -> Reader {
    Reader {
        service: service.to_owned(),
        variable: variable.to_owned(),
        default: default.map(str::to_owned),
        met: true,
        needs: std::collections::BTreeMap::new(),
    }
}

fn listing() -> SettingsReport {
    SettingsReport {
        settings: vec![
            SettingRead {
                name: "gluetun:countries".to_owned(),
                whose: Owner::Namespace {
                    namespace: "gluetun".to_owned(),
                },
                readers: vec![reader("gluetun", "SERVER_COUNTRIES", Some("Netherlands"))],
                value: Some("Belgium".to_owned()),
                default: None,
                environment: Some("VPN_COUNTRIES".to_owned()),
                choices: None,
                description: None,
                note: None,
            },
            SettingRead {
                name: "gluetun:provider".to_owned(),
                whose: Owner::Namespace {
                    namespace: "gluetun".to_owned(),
                },
                readers: vec![reader("gluetun", "VPN_SERVICE_PROVIDER", Some(""))],
                value: None,
                default: None,
                environment: None,
                choices: None,
                description: None,
                note: None,
            },
            SettingRead {
                name: "LEMONFIBER_DEVICE_KEY_APPS".to_owned(),
                whose: Owner::Core,
                readers: Vec::new(),
                value: None,
                default: None,
                environment: None,
                choices: None,
                description: None,
                note: None,
            },
            SettingRead {
                name: "LEMONFIBER_GUIDE_HOURS".to_owned(),
                whose: Owner::Core,
                readers: Vec::new(),
                value: None,
                default: Some("12".to_owned()),
                environment: None,
                choices: None,
                description: None,
                note: None,
            },
        ],
        secrets: vec![SecretRead {
            name: "komga:token".to_owned(),
            whose: Owner::Namespace {
                namespace: "komga".to_owned(),
            },
            readers: vec![reader("komga", "KOMGA_TOKEN", None)],
            from: Some(SecretFrom::Recipe),
            held: true,
        }],
        change: None,
        entered: None,
        rehearsed: false,
        unvetted: None,
        waiting: Vec::new(),
        guards: Vec::new(),
        unsettled: Vec::new(),
    }
}

fn change(value: Option<&str>, applied: bool) -> SettingChange {
    SettingChange {
        settings: vec![SettingMove {
            setting: "gluetun:countries".to_owned(),
            was: Some("Netherlands".to_owned()),
            value: value.map(str::to_owned),
            consequence: None,
            default: lemonfiber_core::model::SettingDefault::Declared {
                value: String::new(),
            },
        }],
        regenerates: vec!["gluetun".to_owned()],
        restarts: Vec::new(),
        applied,
        agreement: "1a2b3c4d-5e6f7a8b".to_owned(),
        unrestarted: None,
        proved: Vec::new(),
        stopped: Vec::new(),
        unstopped: Vec::new(),
        unchecked: Vec::new(),
        unasked: None,
        waiting: Vec::new(),
        starts: Vec::new(),
        deferred: Vec::new(),
        claimed: Vec::new(),
    }
}

#[test]
fn the_listing_reads_each_setting_with_its_readers_and_each_secret_without_its_value() {
    let text = super::settings(&listing()).text();
    assert_eq!(
        text,
        "Settings the services read:\n\
         \n  gluetun:countries  set to Belgium  (gluetun's)\n\
         \x20   reads     gluetun as SERVER_COUNTRIES, Netherlands by default\n\
         \x20   held      in the environment file as VPN_COUNTRIES\n\
         \n  gluetun:provider  at its default  (gluetun's)\n\
         \x20   reads     gluetun as VPN_SERVICE_PROVIDER, empty by default\n\
         \n  LEMONFIBER_DEVICE_KEY_APPS  at its default  (the core's)\n\
         \x20   reads     nothing in the stack; the core reads it\n\
         \n  LEMONFIBER_GUIDE_HOURS  at its default, 12  (the core's)\n\
         \x20   reads     nothing in the stack; the core reads it\n\
         \n\
         Secrets the services read, never shown:\n\
         \n  komga:token  held, captured by a recipe  (komga's)\n\
         \x20   reads     komga as KOMGA_TOKEN\n\
         \n\
         Change one with lemonfiber settings set <setting>=<value>; a secret a service waits \
         for is entered with lemonfiber settings secret <secret>, and one held is replaced \
         with lemonfiber credentials --rotate."
    );
}

#[test]
fn a_change_unanswered_names_what_it_regenerates_and_the_offer_to_answer() {
    let report = SettingsReport {
        change: Some(change(Some("Belgium, France"), false)),
        ..listing()
    };
    assert_eq!(
        super::settings(&report).text(),
        "gluetun:countries would hold Belgium, France.\n\
         \x20 was          Netherlands\n\
         \x20 regenerates  gluetun\n\
         \x20 restarts     nothing, as nothing running reads it\n\
         \n\
         Nothing has been changed. To make the change, answer this offer by name:\n\
         \x20 lemonfiber settings set \"gluetun:countries=Belgium, France\" --offer \
         1a2b3c4d-5e6f7a8b"
    );
}

#[test]
fn a_clear_made_says_the_default_is_written_again_and_what_was_not_restarted() {
    let mut made = change(None, true);
    made.restarts = vec!["gluetun".to_owned()];
    made.starts = vec!["torrents".to_owned()];
    made.unrestarted = Some("the engine is not running".to_owned());
    for one in &mut made.settings {
        one.consequence =
            Some("changing this affects which provider carries the torrents".to_owned());
    }
    let report = SettingsReport {
        change: Some(made),
        ..listing()
    };
    assert_eq!(
        super::settings(&report).text(),
        "gluetun:countries was cleared, so its default, empty, is written again.\n\
         \x20 was          Netherlands\n\
         \x20 regenerates  gluetun\n\
         \x20 restarts     gluetun\n\
         \x20 starts       torrents\n\
         \n\
         changing this affects which provider carries the torrents\n\
         \n\
         The change is made, and what reads it was not restarted: the engine is not running"
    );
}

#[test]
fn a_release_no_running_form_holds_says_the_next_start_of_its_form_starts_it() {
    let mut made = change(Some("Belgium"), true);
    made.deferred = vec!["trackarr".to_owned(), "trackarr-tracker".to_owned()];
    let text = super::settings(&SettingsReport {
        change: Some(made),
        ..listing()
    })
    .text();
    assert!(
        text.ends_with(
            "\n\nNot started, as no form holding it is running; the next start of one starts \
             it: trackarr, trackarr-tracker"
        ),
        "{text}"
    );
    assert!(!text.contains("  starts "), "{text}");

    let entered = SettingsReport {
        entered: Some(lemonfiber_core::model::SecretEntered {
            secret: "trackarr:key".to_owned(),
            whose: Owner::Namespace {
                namespace: "trackarr".to_owned(),
            },
            held: true,
            restarts: Vec::new(),
            starts: Vec::new(),
            deferred: vec!["trackarr-adapter".to_owned()],
            unrestarted: None,
            proved: Vec::new(),
            stopped: Vec::new(),
            unstopped: Vec::new(),
            unchecked: Vec::new(),
            unasked: None,
            claimed: Vec::new(),
        }),
        ..listing()
    };
    assert!(super::settings(&entered).text().contains(
        "Not started, as no form holding it is running; the next start of one starts it: \
         trackarr-adapter"
    ));
}

#[test]
fn a_change_moving_several_settings_names_each_and_answers_them_together() {
    let mut several = change(Some("openvpn"), false);
    several.settings = vec![
        SettingMove {
            setting: "gluetun:provider".to_owned(),
            was: None,
            value: Some("private internet access".to_owned()),
            consequence: None,
            default: lemonfiber_core::model::SettingDefault::Declared {
                value: "mullvad".to_owned(),
            },
        },
        SettingMove {
            setting: "gluetun:vpn-type".to_owned(),
            was: Some("wireguard".to_owned()),
            value: Some("openvpn".to_owned()),
            consequence: None,
            default: lemonfiber_core::model::SettingDefault::Declared {
                value: "wireguard".to_owned(),
            },
        },
    ];
    let report = SettingsReport {
        change: Some(several),
        ..listing()
    };
    assert_eq!(
        super::settings(&report).text(),
        "gluetun:provider would hold private internet access.\n\
         \x20 was          at its default, mullvad\n\
         \n\
         gluetun:vpn-type would hold openvpn.\n\
         \x20 was          wireguard\n\
         \n\
         \x20 regenerates  gluetun\n\
         \x20 restarts     nothing, as nothing running reads them\n\
         \n\
         Nothing has been changed. To make the change, answer this offer by name:\n\
         \x20 lemonfiber settings set \"gluetun:provider=private internet access\" \
         \"gluetun:vpn-type=openvpn\" --offer 1a2b3c4d-5e6f7a8b"
    );
}

#[test]
fn a_rehearsed_clear_says_it_was_a_rehearsal_and_names_the_clear() {
    let report = SettingsReport {
        change: Some(change(None, false)),
        rehearsed: true,
        ..listing()
    };
    let text = super::settings(&report).text();
    assert!(
        text.starts_with("gluetun:countries would be cleared"),
        "{text}"
    );
    assert!(
        text.contains("Nothing was written, because this was a rehearsal."),
        "{text}"
    );
    assert!(
        text.ends_with("  lemonfiber settings clear gluetun:countries --offer 1a2b3c4d-5e6f7a8b"),
        "{text}"
    );
}

#[test]
fn every_source_of_a_secret_is_said_and_a_stack_reading_none_says_so() {
    let secret = |name: &str, from: Option<SecretFrom>| SecretRead {
        name: name.to_owned(),
        whose: Owner::Namespace {
            namespace: "reader".to_owned(),
        },
        readers: Vec::new(),
        from,
        held: false,
    };
    let report = SettingsReport {
        secrets: vec![
            secret("reader:typed", Some(SecretFrom::Operator)),
            secret("reader:granted", Some(SecretFrom::Granted)),
            secret("reader:minted", Some(SecretFrom::Minted)),
            secret("reader:none", None),
        ],
        ..listing()
    };
    let text = super::settings(&report).text();
    assert!(
        text.contains("  reader:typed  not held, entered by you  (reader's)"),
        "{text}"
    );
    assert!(
        text.contains("  reader:granted  not held, another service's credential, granted"),
        "{text}"
    );
    assert!(
        text.contains("  reader:minted  not held, made by lemonfiber at install  (reader's)"),
        "{text}"
    );
    assert!(
        text.contains("  reader:none  not held  (reader's)"),
        "{text}"
    );
    let empty = SettingsReport {
        secrets: Vec::new(),
        ..listing()
    };
    assert!(super::settings(&empty)
        .text()
        .contains("  No service reads a secret."));
}

#[test]
fn a_set_made_says_what_it_now_holds() {
    let report = SettingsReport {
        change: Some(change(Some("Belgium"), true)),
        ..listing()
    };
    let text = super::settings(&report).text();
    assert!(
        text.starts_with("gluetun:countries now holds Belgium.\n"),
        "{text}"
    );
    assert!(!text.contains("--offer"), "{text}");
}

#[test]
fn a_change_names_the_operators_overlay_as_unvetted_where_there_is_one() {
    let overlay = lemonfiber_core::model::Unvetted {
        overlay: "/home/op/.config/lemonfiber/overlay.yml".to_owned(),
        services: vec!["gluetun".to_owned()],
    };
    let report = SettingsReport {
        change: Some(change(Some("Belgium"), false)),
        unvetted: Some(overlay.clone()),
        ..listing()
    };
    let said = super::settings(&report).text();
    assert!(
        said.ends_with(
            "\n\nUnvetted: your overlay /home/op/.config/lemonfiber/overlay.yml is merged over \
             the project and changes gluetun; nothing in it is held to what lemonfiber checks."
        ),
        "{said}"
    );
    let listed = super::settings(&SettingsReport {
        unvetted: Some(overlay),
        ..listing()
    })
    .text();
    assert!(!listed.contains("Unvetted"), "{listed}");
}

#[test]
fn a_setting_with_choices_lists_each_and_a_reference_says_what_it_is_written_beside() {
    let mut report = listing();
    let first = Reader {
        needs: [("gluetun:vpn-type".to_owned(), vec!["openvpn".to_owned()])].into(),
        met: false,
        ..reader("gluetun", "OPENVPN_PROTOCOL", Some("udp"))
    };
    let two = Reader {
        needs: [(
            "gluetun:vpn-type".to_owned(),
            vec!["openvpn".to_owned(), "custom".to_owned()],
        )]
        .into(),
        met: true,
        ..reader("gluetun", "PORT", Some("0"))
    };
    report.settings = vec![SettingRead {
        name: "gluetun:provider".to_owned(),
        whose: Owner::Namespace {
            namespace: "gluetun".to_owned(),
        },
        readers: vec![first, two],
        value: None,
        default: None,
        environment: None,
        choices: Some(vec![
            Choosable {
                value: "mullvad".to_owned(),
                needs: std::collections::BTreeMap::new(),
                open: true,
                description: None,
            },
            Choosable {
                value: "pia".to_owned(),
                needs: [("gluetun:vpn-type".to_owned(), vec!["openvpn".to_owned()])].into(),
                open: false,
                description: None,
            },
            Choosable {
                value: "proton".to_owned(),
                needs: [("gluetun:vpn-type".to_owned(), vec!["wireguard".to_owned()])].into(),
                open: true,
                description: None,
            },
        ]),
        description: None,
        note: None,
    }];
    let text = super::settings(&report).text();
    assert!(
        text.contains(
            "    reads     gluetun as OPENVPN_PROTOCOL, udp by default, written where \
             gluetun:vpn-type is openvpn, which is not so now\n"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "    reads     gluetun as PORT, 0 by default, written where gluetun:vpn-type is one \
             of openvpn, custom\n"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "    choices   mullvad, pia (where gluetun:vpn-type is openvpn; not now), proton \
             (where gluetun:vpn-type is wireguard)"
        ),
        "{text}"
    );
}

#[test]
fn what_a_value_has_its_readers_do_is_said_beside_the_setting() {
    let mut report = listing();
    for setting in &mut report.settings {
        setting.note = Some("The service answers at any address.".to_owned());
    }
    let text = super::settings(&report).text();
    assert!(
        text.contains("    note      The service answers at any address.\n"),
        "{text}"
    );
}

#[test]
fn a_described_setting_says_what_it_is_for_and_each_described_choice_what_it_means() {
    let mut report = listing();
    let choice = |value: &str, description: Option<&str>| Choosable {
        value: value.to_owned(),
        needs: std::collections::BTreeMap::new(),
        open: true,
        description: description.map(str::to_owned),
    };
    report.settings = vec![SettingRead {
        name: "gluetun:provider".to_owned(),
        whose: Owner::Namespace {
            namespace: "gluetun".to_owned(),
        },
        readers: vec![reader("gluetun", "VPN_SERVICE_PROVIDER", Some("mullvad"))],
        value: None,
        default: None,
        environment: None,
        choices: Some(vec![
            choice("mullvad", None),
            choice("airvpn", Some("WireGuard only.")),
        ]),
        description: Some("The VPN provider the tunnel goes through.".to_owned()),
        note: None,
    }];
    let text = super::settings(&report).text();
    assert!(
        text.contains(
            "  gluetun:provider  at its default  (gluetun's)\n\
             \x20   for       The VPN provider the tunnel goes through.\n"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "    choice    mullvad\n\
             \x20   choice    airvpn: WireGuard only.\n"
        ),
        "{text}"
    );
    assert!(!text.contains("choices   "), "{text}");
}

fn moving(value: Option<&str>, was: Option<&str>, default: SettingDefault) -> SettingChange {
    let mut one = change(value, true);
    if let Some(first) = one.settings.first_mut() {
        first.was = was.map(str::to_owned);
        first.default = default;
    }
    one
}

fn first_lines(change: &SettingChange) -> String {
    super::changed(change, false)
        .text()
        .lines()
        .take(4)
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_value_equal_to_its_default_is_said_to_be_the_same_as_it() {
    let said = first_lines(&moving(
        Some("Sweden"),
        None,
        SettingDefault::Declared {
            value: "Sweden".to_owned(),
        },
    ));

    assert!(
        said.starts_with("gluetun:countries now holds Sweden, the same as its default.\n"),
        "{said}"
    );
    assert!(
        said.contains("  was          at its default, Sweden"),
        "{said}"
    );
}

#[test]
fn a_setting_that_held_no_value_says_what_it_fell_back_to() {
    let per_reader = SettingDefault::PerReader {
        readers: vec![ReaderDefault {
            service: "sonarr".to_owned(),
            variable: "TZ".to_owned(),
            default: Some("UTC".to_owned()),
            met: true,
        }],
    };
    for (default, was) in [
        (
            SettingDefault::Nothing,
            "at no value, as nothing declares a default",
        ),
        (per_reader, "at each reader's own default"),
    ] {
        let said = first_lines(&moving(Some("Sweden"), None, default));

        assert!(said.contains(&format!("  was          {was}\n")), "{said}");
    }
}

#[test]
fn a_cleared_setting_with_nothing_declared_writes_nothing() {
    let said = first_lines(&moving(None, Some("Sweden"), SettingDefault::Nothing));

    assert!(
        said.starts_with(
            "gluetun:countries was cleared, and nothing declares a default, so nothing is \
             written for it.\n"
        ),
        "{said}"
    );
}

#[test]
fn a_cleared_setting_whose_readers_differ_names_each_met_reader() {
    let reader = |service: &str, default: &str, met: bool| ReaderDefault {
        service: service.to_owned(),
        variable: "TZ".to_owned(),
        default: Some(default.to_owned()),
        met,
    };
    let said = first_lines(&moving(
        None,
        Some("Europe/Amsterdam"),
        SettingDefault::PerReader {
            readers: vec![
                reader("sonarr", "UTC", true),
                reader("radarr", "", true),
                reader("idle", "Asia/Tokyo", false),
            ],
        },
    ));

    assert_eq!(
        said,
        "gluetun:countries was cleared, so each reader's own default is written again:\n\
         \x20 was          Europe/Amsterdam\n\
         \x20 sonarr as TZ, UTC by default\n\
         \x20 radarr as TZ, empty by default"
    );
}

#[test]
fn a_secret_entered_says_it_is_held_and_what_it_started_never_its_value() {
    let entered = |held: bool, rehearsed: bool, unrestarted: Option<&str>| SettingsReport {
        entered: Some(lemonfiber_core::model::SecretEntered {
            secret: "wireguard:private-key".to_owned(),
            whose: Owner::Namespace {
                namespace: "wireguard".to_owned(),
            },
            held,
            restarts: Vec::new(),
            starts: vec!["wireguard".to_owned()],
            deferred: Vec::new(),
            unrestarted: unrestarted.map(str::to_owned),
            proved: Vec::new(),
            stopped: Vec::new(),
            unstopped: Vec::new(),
            unchecked: Vec::new(),
            unasked: None,
            claimed: Vec::new(),
        }),
        rehearsed,
        ..listing()
    };
    let said = |report: &SettingsReport| -> Vec<String> {
        super::settings(report)
            .text()
            .lines()
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(
        said(&entered(true, false, None)),
        [
            "wireguard:private-key, wireguard's, now holds the value you entered.",
            "  restarts     no running service",
            "  starts       wireguard",
        ]
    );
    assert_eq!(
        said(&entered(false, true, None))
            .first()
            .map(String::as_str),
        Some(
            "wireguard:private-key, wireguard's, would hold the value you entered. Nothing was \
             kept, because this was a rehearsal."
        )
    );
    assert_eq!(
        said(&entered(true, false, Some("the engine did not answer")))
            .last()
            .map(String::as_str),
        Some("The value is kept, and what reads it was not restarted: the engine did not answer")
    );
    let unread = said(&entered(false, true, Some("the engine did not answer")));
    assert_eq!(
        unread.get(1).map(String::as_str),
        Some("  restarts     nothing")
    );
    assert_eq!(
        unread.last().map(String::as_str),
        Some("What reads it could not be restarted: the engine did not answer")
    );
}

#[test]
fn a_change_read_while_what_runs_is_not_known_says_so_before_it_is_made() {
    let mut read = change(None, false);
    read.restarts = Vec::new();
    read.unrestarted = Some("the engine did not answer".to_owned());
    let said = super::settings(&SettingsReport {
        change: Some(read),
        ..listing()
    })
    .text();
    assert!(said.contains("  restarts     nothing\n"), "{said}");
    assert!(
        said.contains("What reads it could not be restarted: the engine did not answer"),
        "{said}"
    );
}

#[test]
fn a_secret_entered_says_what_each_owed_proof_came_to_and_what_was_stopped_or_left_running() {
    let proof =
        |came_to: Option<lemonfiber_core::plugin::Verdict>| lemonfiber_core::plugin::Proving {
            proof: "wireguard-adapter-speaks".to_owned(),
            establishes: String::new(),
            of: Some("wireguard-adapter".to_owned()),
            asks: String::new(),
            why: String::new(),
            came_to,
        };
    let entered =
        |stopped: Vec<String>, unstopped: Vec<lemonfiber_core::model::Unstopped>| SettingsReport {
            entered: Some(lemonfiber_core::model::SecretEntered {
                secret: "wireguard:private-key".to_owned(),
                whose: Owner::Namespace {
                    namespace: "wireguard".to_owned(),
                },
                held: true,
                restarts: Vec::new(),
                starts: vec!["wireguard-adapter".to_owned()],
                deferred: Vec::new(),
                unrestarted: None,
                proved: vec![proof(Some(lemonfiber_core::plugin::Verdict::Failed {
                    faults: vec!["it answered 503".to_owned()],
                }))],
                stopped,
                unstopped,
                unchecked: Vec::new(),
                unasked: None,
                claimed: Vec::new(),
            }),
            ..listing()
        };
    let said = |report: &SettingsReport| super::settings(report).text();
    let stopped = said(&entered(vec!["wireguard-adapter".to_owned()], Vec::new()));
    assert!(
        stopped.contains("  proved       wireguard-adapter-speaks — did not hold: it answered 503"),
        "{stopped}"
    );
    assert!(
        stopped.contains(
            "Stopped again, because a proof owed did not hold, its proofs still owed: \
             wireguard-adapter"
        ),
        "{stopped}"
    );
    let running = said(&entered(
        Vec::new(),
        vec![lemonfiber_core::model::Unstopped {
            service: "wireguard-adapter".to_owned(),
            because: "docker was not found".to_owned(),
        }],
    ));
    assert!(
        running.contains(
            "wireguard-adapter is still running: a proof owed it did not hold, and it could not \
             be stopped again: docker was not found"
        ),
        "{running}"
    );
}

#[test]
fn a_secret_entered_whose_owed_proofs_were_not_settled_or_asked_says_so() {
    let report = SettingsReport {
        entered: Some(lemonfiber_core::model::SecretEntered {
            secret: "wireguard:private-key".to_owned(),
            whose: Owner::Namespace {
                namespace: "wireguard".to_owned(),
            },
            held: true,
            restarts: Vec::new(),
            starts: vec!["wireguard-adapter".to_owned()],
            deferred: Vec::new(),
            unrestarted: None,
            proved: vec![lemonfiber_core::plugin::Proving {
                proof: "wireguard-adapter-speaks".to_owned(),
                establishes: String::new(),
                of: Some("wireguard-adapter".to_owned()),
                asks: String::new(),
                why: String::new(),
                came_to: None,
            }],
            stopped: Vec::new(),
            unstopped: Vec::new(),
            unchecked: Vec::new(),
            unasked: Some("this machine has no stack directory to ask them in".to_owned()),
            claimed: Vec::new(),
        }),
        ..listing()
    };
    let said = super::settings(&report).text();
    assert!(
        said.contains(
            "What the proofs owed what it started came to is not settled: this machine has no \
             stack directory to ask them in"
        ),
        "{said}"
    );
    assert!(
        said.contains("  proved       wireguard-adapter-speaks — not asked"),
        "{said}"
    );
}

mod unchecked;
