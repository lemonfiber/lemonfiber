use std::collections::BTreeMap;

use lemonfiber_plugin::Manifest;

use super::super::waiting::waiting;
use crate::model::{Waiting, Wanted};
use crate::plugin::Installed;

const GUARD: &str = r#"
schema_version = 1

[plugin]
id          = "guard"
name        = "Guard"
version     = "1.0.0"
description = "Carries the downloads through a tunnel"
without_it  = "Downloads over the open line"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "tunnel"
name        = "Tunnel"
image       = "example.invalid/tunnel"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
criticality = "important"
config_path = "/config"

[service.env]
VPN_TYPE      = { setting = "guard:vpn-type", default = "wireguard", description = "The protocol the tunnel speaks.", one_of = ["wireguard", "openvpn"] }
ACCOUNT       = { setting = "guard:account", default = "", recorded_with = "0000" }
WIREGUARD_KEY = { secret = "wireguard-key" }
OPENVPN_USER  = { secret = "openvpn-user" }

[[secret]]
id            = "wireguard-key"
of            = "tunnel"
why           = "Dials the tunnel"
recorded_with = "minted"
needs         = { "guard:vpn-type" = ["wireguard"] }

[[secret]]
id            = "openvpn-user"
of            = "tunnel"
why           = "Signs in over OpenVPN"
recorded_with = "minted"
needs         = { "guard:vpn-type" = ["openvpn"] }
"#;

fn guard() -> Vec<Installed> {
    Manifest::from_toml(GUARD)
        .iter()
        .map(Installed::of)
        .collect()
}

/// What waits, where the settings hold what `recorded` lists and the secrets `held`
/// names hold a value.
fn waits(recorded: &[(&str, &str)], held: &[&str]) -> Vec<Waiting> {
    let ctx = crate::test_support::a_context().build();
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let Some(manifest) = manifest else {
        unreachable!("the stack reads");
    };
    let recorded: BTreeMap<&str, &str> = recorded.iter().copied().collect();
    guarded(waiting(
        &manifest,
        &guard(),
        &|name| recorded.get(name).map(|value| (*value).to_owned()),
        &|name| held.contains(&name),
    ))
}

/// What of `waiting` is the guard plugin's tunnel, leaving what the stack's own services
/// wait for to the tests of the stack.
fn guarded(waiting: Vec<Waiting>) -> Vec<Waiting> {
    waiting
        .into_iter()
        .filter(|one| one.service == "tunnel")
        .collect()
}

fn tunnel(wants: Vec<Wanted>) -> Vec<Waiting> {
    vec![Waiting {
        service: "tunnel".to_owned(),
        wants,
    }]
}

#[test]
fn a_service_waits_for_what_only_the_operator_holds_where_its_needs_are_met() {
    assert_eq!(guard().len(), 1, "the plugin reads");
    assert_eq!(
        waits(&[], &[]),
        tunnel(vec![
            Wanted::Setting {
                setting: "guard:account".to_owned(),
                choices: None,
                description: None,
            },
            Wanted::Secret {
                secret: "guard:wireguard-key".to_owned(),
                shown: None,
            },
        ])
    );
    assert_eq!(
        waits(&[("guard:vpn-type", "openvpn")], &["guard:wireguard-key"]),
        tunnel(vec![
            Wanted::Setting {
                setting: "guard:account".to_owned(),
                choices: None,
                description: None,
            },
            Wanted::Secret {
                secret: "guard:openvpn-user".to_owned(),
                shown: None,
            },
        ])
    );
    assert_eq!(
        waits(
            &[("guard:vpn-type", "openvpn"), ("guard:account", "me")],
            &["guard:openvpn-user"]
        ),
        Vec::new()
    );
}

#[test]
fn a_setting_holding_a_value_outside_its_choices_is_waited_for_with_them() {
    assert_eq!(
        waits(&[("guard:vpn-type", "ipsec"), ("guard:account", "me")], &[]),
        tunnel(vec![Wanted::Setting {
            setting: "guard:vpn-type".to_owned(),
            choices: Some(vec!["wireguard".to_owned(), "openvpn".to_owned()]),
            description: Some("The protocol the tunnel speaks.".to_owned()),
        }])
    );
}

#[test]
fn a_service_running_through_one_held_back_is_held_back_waiting_for_it() {
    let placed = |pairs: &[(&str, &str)]| crate::topology::Topology {
        placed: pairs
            .iter()
            .map(|(service, host)| {
                (
                    (*service).to_owned(),
                    crate::topology::Placed::Inside((*host).to_owned()),
                )
            })
            .chain([("alone".to_owned(), crate::topology::Placed::Nowhere)])
            .collect(),
        ..crate::topology::Topology::default()
    };
    let held = |service: &str, host: &str| Waiting {
        service: service.to_owned(),
        wants: vec![Wanted::Service {
            service: host.to_owned(),
        }],
    };
    let tunnel = tunnel(vec![Wanted::Secret {
        secret: "guard:wireguard-key".to_owned(),
        shown: None,
    }]);
    let mut found = super::super::waiting::through(
        tunnel.clone(),
        &placed(&[
            ("torrents", "tunnel"),
            ("seeding", "torrents"),
            ("free", "elsewhere"),
        ]),
        &[],
    );
    found.sort_by(|one, other| one.service.cmp(&other.service));
    let mut expected = tunnel.clone();
    expected.extend([held("seeding", "torrents"), held("torrents", "tunnel")]);
    expected.sort_by(|one, other| one.service.cmp(&other.service));
    assert_eq!(found, expected);
    assert_eq!(
        super::super::waiting::through(Vec::new(), &placed(&[("torrents", "tunnel")]), &[]),
        Vec::new()
    );
}

#[tokio::test]
async fn status_names_each_service_held_back_beside_the_services_and_not_among_them() {
    let machine = super::changing::holding("waiting-status", super::changing::running(&[]), GUARD);
    let report = crate::app::dispatch(
        crate::app::Command::Status { forms: Vec::new() },
        &machine.ctx,
    )
    .await;
    let Ok(crate::app::Outcome::Status(report)) = report else {
        unreachable!("the status reads");
    };
    assert_eq!(
        guarded(report.waiting),
        tunnel(vec![
            Wanted::Setting {
                setting: "guard:account".to_owned(),
                choices: None,
                description: None,
            },
            Wanted::Secret {
                secret: "guard:wireguard-key".to_owned(),
                shown: None,
            },
        ])
    );
    assert!(
        !report.services.iter().any(|service| service.id == "tunnel"),
        "{:?}",
        report.services
    );
}

#[tokio::test]
async fn a_settings_change_names_what_waits_once_it_is_made() {
    let machine = super::changing::holding("waiting-change", super::changing::running(&[]), GUARD);
    let change = super::changing::change(
        super::changing::asking(
            &machine.ctx,
            &[
                ("guard:vpn-type", Some("openvpn")),
                ("guard:account", Some("me")),
            ],
            None,
        )
        .await,
    );
    assert_eq!(
        change.map(|one| guarded(one.waiting)),
        Some(tunnel(vec![Wanted::Secret {
            secret: "guard:openvpn-user".to_owned(),
            shown: None,
        }]))
    );
}

/// The profile the project written for `machine` gives the guard's service.
fn profile(machine: &super::changing::Machine) -> Option<String> {
    let text = std::fs::read_to_string(&machine.document).unwrap_or_default();
    serde_norway::from_str::<serde_norway::Value>(&text)
        .ok()?
        .get("services")?
        .get("tunnel")?
        .get("profiles")?
        .get(0)?
        .as_str()
        .map(str::to_owned)
}

/// The change giving the guard's service the last thing it waits for on `machine`, made:
/// its key held first, then its account given and agreed to.
async fn released(machine: &super::changing::Machine) -> Option<crate::model::SettingChange> {
    let at = crate::settings::secrets_at(&machine.ctx).unwrap_or_default();
    let keeping = [crate::settings::Keeping {
        name: "guard:wireguard-key",
        value: "a-key",
        from: crate::settings::Source::Operator,
        at: 1,
    }];
    assert!(crate::settings::kept(
        &at,
        &keeping,
        &lemonfiber_fixtures::ports::Chance::cycling(),
        &|_| Ok(())
    )
    .is_ok());
    let given = [("guard:account", Some("me"))];
    let offer = super::changing::change(super::changing::asking(&machine.ctx, &given, None).await)
        .map(|one| one.agreement)
        .unwrap_or_default();
    super::changing::change(super::changing::asking(&machine.ctx, &given, Some(&offer)).await)
}

/// Whether `machine`'s runner was asked to bring the guard's service up.
fn upped(machine: &super::changing::Machine) -> bool {
    machine.runner.seen().iter().any(|argv| {
        argv.iter().any(|word| word == "up") && argv.last().map(String::as_str) == Some("tunnel")
    })
}

#[tokio::test]
async fn a_service_held_back_is_written_apart_and_started_by_the_act_giving_its_last_need() {
    let machine = super::changing::holding(
        "waiting-released",
        super::changing::running(&["console"]),
        GUARD,
    );
    assert_eq!(profile(&machine).as_deref(), Some(crate::project::WAITING));

    let made = released(&machine).await;

    assert_eq!(made.as_ref().map(|one| one.applied), Some(true));
    assert_eq!(
        made.as_ref()
            .map(|one| (one.starts.clone(), one.deferred.clone())),
        Some((vec!["tunnel".to_owned()], Vec::new()))
    );
    assert_eq!(made.map(|one| guarded(one.waiting)), Some(Vec::new()));
    assert_ne!(profile(&machine).as_deref(), Some(crate::project::WAITING));
    assert!(upped(&machine));
}

#[tokio::test]
async fn a_service_released_while_no_form_runs_is_not_started_and_waits_for_its_form() {
    let machine =
        super::changing::holding("waiting-unformed", super::changing::running(&[]), GUARD);

    let made = released(&machine).await;

    assert_eq!(made.as_ref().map(|one| one.applied), Some(true));
    assert_eq!(
        made.as_ref()
            .map(|one| (one.starts.clone(), one.deferred.clone())),
        Some((Vec::new(), vec!["tunnel".to_owned()]))
    );
    assert_eq!(made.map(|one| guarded(one.waiting)), Some(Vec::new()));
    assert_ne!(profile(&machine).as_deref(), Some(crate::project::WAITING));
    assert!(!upped(&machine), "{:?}", machine.runner.seen());
}

#[tokio::test]
async fn a_service_released_after_the_stack_was_stopped_waits_for_its_form() {
    let machine = super::changing::holding(
        "waiting-stopped",
        super::changing::running(&["console"]),
        GUARD,
    );
    let mut returning = crate::autostart::Returning::default();
    returning.started(&[]);
    returning.stopped();
    crate::autostart::run::save(&machine.ctx, &returning);

    let made = released(&machine).await;

    assert_eq!(
        made.as_ref()
            .map(|one| (one.starts.clone(), one.deferred.clone())),
        Some((Vec::new(), vec!["tunnel".to_owned()]))
    );
    assert!(!upped(&machine), "{:?}", machine.runner.seen());
}

#[tokio::test]
async fn a_part_on_offer_to_install_is_never_started_by_a_release_with_its_form_running() {
    let machine = super::changing::holding(
        "waiting-offered",
        super::changing::running(&["console"]),
        GUARD,
    );
    let manifest = machine.ctx.stack.checked_manifest(machine.ctx.today());
    let register = crate::app::plugins::read(&machine.ctx);
    let (Ok(manifest), Ok(register)) = (manifest, register) else {
        unreachable!("the machine holds its stack and its register");
    };
    assert!(manifest.services.iter().any(|one| one.id == "caddy"));
    if let Some(project) = machine.document.parent() {
        let _ = std::fs::remove_dir_all(crate::plugin::configuration(project, "caddy"));
    }
    assert!(!crate::app::plugins::moving_in::Ran::here(&machine.ctx)
        .await
        .has_run("caddy"));

    let parted = super::super::forming::parted(
        &machine.ctx,
        &manifest,
        register.installed(),
        vec!["caddy".to_owned(), "tunnel".to_owned()],
    )
    .await;

    assert_eq!(
        parted,
        (vec!["tunnel".to_owned()], vec!["caddy".to_owned()])
    );
}

#[tokio::test]
async fn a_secret_whose_needs_stop_being_met_keeps_the_value_already_held() {
    let machine = super::changing::holding("waiting-kept", super::changing::running(&[]), GUARD);
    let at = crate::settings::secrets_at(&machine.ctx).unwrap_or_default();
    let keeping = [crate::settings::Keeping {
        name: "guard:openvpn-user",
        value: "someone",
        from: crate::settings::Source::Operator,
        at: 1,
    }];
    assert!(crate::settings::kept(
        &at,
        &keeping,
        &lemonfiber_fixtures::ports::Chance::cycling(),
        &|_| Ok(())
    )
    .is_ok());
    let held = || {
        crate::settings::Secrets::at(&at)
            .ok()
            .and_then(|secrets| secrets.value("guard:openvpn-user").map(str::to_owned))
    };

    for value in ["openvpn", "wireguard"] {
        let made = super::changing::change(
            super::changing::agreed(&machine.ctx, "guard:vpn-type", Some(value)).await,
        );
        assert_eq!(made.map(|one| one.applied), Some(true), "{value}");
        assert_eq!(held().as_deref(), Some("someone"), "{value}");
    }
}

/// The stack's own service a plugin runs in the place of waits for nothing any more: the
/// plugin's does, and the service is listed once.
#[test]
fn a_service_a_plugin_runs_in_the_place_of_waits_once_for_what_the_plugin_s_does() {
    let ctx = crate::test_support::a_context().build();
    let Some(manifest) = ctx.stack.checked_manifest(ctx.today()).ok() else {
        unreachable!("the stack reads");
    };
    let services = |installed: &[Installed]| {
        waiting(&manifest, installed, &|_| None, &|_| false)
            .into_iter()
            .filter(|one| one.service != "tunnel")
            .collect::<Vec<_>>()
    };
    let own = services(&[]);
    assert!(!own.is_empty(), "a service of the stack waits");

    for one in &own {
        let placed: Vec<Installed> =
            Manifest::from_toml(&GUARD.replace("\"tunnel\"", &format!("{:?}", one.service)))
                .iter()
                .map(Installed::of)
                .collect();
        assert_eq!(placed.len(), 1, "{} reads", one.service);
        let named: Vec<Waiting> = services(&placed)
            .into_iter()
            .filter(|found| found.service == one.service)
            .collect();
        assert_eq!(named.len(), 1, "{}: {named:?}", one.service);
        assert!(
            named.iter().flat_map(|found| &found.wants).any(
                |want| matches!(want, Wanted::Secret { secret, .. } if secret == "guard:wireguard-key")
            ),
            "{named:?}"
        );
    }
}

/// A setting of a service a plugin runs in the place of is read once by it: no reader is
/// listed twice, whichever service of the stack is taken over.
#[test]
fn no_reader_of_a_setting_is_listed_twice() {
    let ctx = crate::test_support::a_context().build();
    let Some(manifest) = ctx.stack.checked_manifest(ctx.today()).ok() else {
        unreachable!("the stack reads");
    };
    let mut taken_over = 0;
    for service in crate::project::declared(&manifest) {
        let mut taking = guard();
        for placed in taking.iter_mut().flat_map(|one| &mut one.services) {
            placed.service.clone_from(&service.id);
            placed.fields.env.clone_from(&service.env);
        }
        let readers = crate::settings::readers::readers(&manifest, &taking, &|_| None);
        for read in readers.settings.values().chain(readers.secrets.values()) {
            let mut once = read.clone();
            once.dedup();
            assert_eq!(&once, read, "{}", service.id);
            taken_over += read.iter().filter(|one| one.service == service.id).count();
        }
    }
    assert!(taken_over > 0, "a service of the stack reads a setting");
}
