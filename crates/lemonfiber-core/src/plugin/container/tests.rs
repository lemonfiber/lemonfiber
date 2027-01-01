use std::collections::BTreeSet;

use lemonfiber_plugin::{Manifest, Shape};

use super::super::installed::{Installed, Placed, Reached};
use super::{LOOPBACK, PROFILE};
use crate::project::Reading;
use crate::project::entry::{HOUSEHOLD, LIBRARY, Tier};

/// The digest the fixtures pin, written once so the entry and the manifest below
/// cannot pin different things while claiming to describe one install.
const DIGEST: &str = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945";

/// The entry a household service that handles media is written as.
const HOUSEHOLD_ENTRY: &str = "services:\n  \
         kiosk:\n    \
         image: ghcr.io/example/kiosk@sha256:\
         4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945\n    \
         profiles:\n    \
         - plugin-kiosk\n    \
         restart: unless-stopped\n    \
         environment:\n      \
         TZ: Europe/Amsterdam\n    \
         ports:\n    \
         - 0.0.0.0:25690:25690\n    \
         volumes:\n    \
         - ./data:/data\n    \
         - ./config/kiosk:/config\n    \
         networks:\n    \
         - ask__kiosk__proxy.front__caddy\n    \
         - own__kiosk\n    \
         security_opt:\n    \
         - no-new-privileges:true\n    \
         cap_drop:\n    \
         - ALL\n    \
         cap_add:\n    \
         - CHOWN\n    \
         - DAC_OVERRIDE\n    \
         - FOWNER\n    \
         - SETGID\n    \
         - SETUID\n    \
         - KILL\n    \
         pids_limit: 1024\n";

/// One service, as installing a plugin settles it.
fn placed() -> Placed {
    Placed {
        fields: lemonfiber_manifest::container::Fields::default(),
        service: "kiosk".to_owned(),
        image: "ghcr.io/example/kiosk".to_owned(),
        digest: DIGEST.to_owned(),
        tag: "1.11.0".to_owned(),
        built_on: None,
        config_path: "/config".to_owned(),
        takes_data: true,
        reached: Some(Reached::Household {
            port: 25690,
            hostname: "comics".to_owned(),
            group: Some("Library".to_owned()),
        }),
        provides: Vec::new(),
        name: "Kiosk".to_owned(),
        description: "Reads comics".to_owned(),
        icon: None,
        hidden: false,
        health: None,
        listens: None,
        contract: None,
        media_types: Vec::new(),
        networks: Vec::new(),
        speaks: Vec::new(),
        fronts: None,
        upstream: std::collections::BTreeMap::new(),
        native: None,
        replaces: None,
        shape: None,
        asks: Vec::new(),
        reaches: None,
        asks_for: None,
        memory_mib: None,
        offers: std::collections::BTreeMap::new(),
        starting: None,
    }
}

/// The record one such service is held in.
pub(super) fn installed(services: Vec<Placed>) -> Installed {
    Installed {
        granted: Vec::new(),
        declined: Vec::new(),
        plugin: "kiosk".to_owned(),
        version: "1.0.0".to_owned(),
        name: None,
        description: None,
        services,
        provides: Vec::new(),
        contributions: Vec::new(),
        run_proofs: Vec::new(),
        request_proofs: Vec::new(),
        owed: Vec::new(),
        marked: Vec::new(),
        declared: crate::plugin::Declaration::default(),
        recipes: Vec::new(),
        from: String::new(),
        revision: String::new(),
        signed: String::new(),
        images: Vec::new(),
        manifest: String::new(),
        tree: String::new(),
        installed_at: None,
        forms: Vec::new(),
    }
}

/// The entries the project writes for `installed`'s services, read as `reading` answers.
pub(super) fn written(installed: &Installed, reading: &Reading<'_>) -> String {
    installed.project_entries(reading)
}

/// The document written for one placed service.
fn document(one: Placed) -> String {
    written(&installed(vec![one]), &Reading::bare())
}

/// The whole entry, written out once so a reader can see what is claimed below.
///
/// Asserted whole rather than line by line. What this generates is a file a
/// container engine reads, and a test that checked each line for a substring
/// would pass on a document whose lines are in an order Compose does not accept.
#[test]
fn the_entry_is_the_one_the_contract_describes() {
    assert_eq!(document(placed()), HOUSEHOLD_ENTRY);
}

/// A manifest this build installs, for the one test that joins the two halves.
const INSTALLABLE: &str = r#"
schema_version = 1

[plugin]
id          = "kiosk"
name        = "Kiosk"
version     = "1.0.0"
description = "Reads your comics on any screen"
without_it  = "Comics on disk, nothing to read them with"
upstream    = "https://github.com/example/kiosk"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "kiosk"
name        = "Kiosk"
image       = "ghcr.io/example/kiosk"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.11.0"
port        = 25690
bind        = "lan"
criticality = "enhancing"
takes_data  = true
config_path = "/config"

[[wiring]]
hostname        = "comics"
dashboard_group = "Library"
"#;

/// The entry is what installing an actual manifest comes to.
///
/// Everything else here is asked of records built by hand, which is what lets the
/// generator be put in front of shapes a manifest cannot currently produce. This
/// one is the join: without it the generator could be written against a record no
/// install ever settles, and every test above would still pass.
#[test]
fn the_entry_is_written_from_what_installing_a_manifest_settles() {
    let written_for = Manifest::from_toml(INSTALLABLE)
        .ok()
        .map(|manifest| written(&Installed::of(&manifest), &Reading::bare()));
    assert_eq!(written_for.as_deref(), Some(HOUSEHOLD_ENTRY));
}

/// The digest is what runs, and the tag never reaches the entry.
///
/// Both halves, because a generator that wrote neither would pass a test that
/// only looked for the tag's absence.
#[test]
fn what_runs_is_the_digest_and_never_the_tag() {
    let entry = document(placed());
    assert!(entry.contains(&format!("@{DIGEST}")), "got: {entry}");
    assert!(!entry.contains("1.11.0"), "got: {entry}");
}

/// A service that speaks a contract runs as the operator, so it can read the key written
/// readable by that uid alone; one that speaks none is written with no user at all.
#[test]
fn an_adapter_runs_as_the_operator_and_nothing_else_is_given_a_user() {
    let adapter = document(Placed {
        speaks: vec!["media.serve@1".to_owned()],
        listens: Some(8080),
        ..placed()
    });
    let user = read(&adapter)
        .get("services")
        .and_then(|services| services.get("kiosk"))
        .and_then(|entry| entry.get("user"))
        .and_then(serde_norway::Value::as_str)
        .map(str::to_owned);
    assert_eq!(user.as_deref(), Some("1000:1000"), "got: {adapter}");
    let mut carried = keys(&adapter);
    assert!(carried.remove("user"), "got: {adapter}");
    let permitted: BTreeSet<String> = KEYS.iter().map(|&key| key.to_owned()).collect();
    assert!(carried.is_subset(&permitted), "got: {adapter}");
    for stranger in shapes() {
        assert!(!keys(&stranger).contains("user"), "got: {stranger}");
    }
}

/// An adapter runs as whoever owns what lemonfiber writes for it, whatever the operator
/// chose for the services, and never as root.
#[test]
fn an_adapter_runs_as_the_owner_of_its_configuration_whatever_the_services_run_as() {
    let user_of = |owner: Option<(u32, u32)>| {
        let operator = |key: &str| (key == "PUID" || key == "PGID").then(|| "2000".to_owned());
        let written = written(
            &installed(vec![Placed {
                speaks: vec!["media.serve@1".to_owned()],
                listens: Some(8080),
                ..placed()
            }]),
            &Reading {
                operator: &operator,
                owner,
                ..Reading::bare()
            },
        );
        read(&written)
            .get("services")
            .and_then(|services| services.get("kiosk"))
            .and_then(|entry| entry.get("user"))
            .and_then(serde_norway::Value::as_str)
            .map(str::to_owned)
    };
    assert_eq!(user_of(None).as_deref(), Some("1000:1000"));
    let operator = crate::plugin::adapting::as_adapter((1001, 121));
    assert_eq!(user_of(Some(operator)).as_deref(), Some("1001:121"));
    let root = crate::plugin::adapting::as_adapter((0, 0));
    assert_eq!(user_of(Some(root)).as_deref(), Some("1000:1000"));
}

/// The library is mounted for a service that said it handles media, and no other.
#[test]
fn the_library_is_mounted_only_where_the_manifest_said_it_is_wanted() {
    assert!(document(placed()).contains(LIBRARY));

    let without = document(Placed {
        takes_data: false,
        ..placed()
    });
    assert!(!without.contains(LIBRARY), "got: {without}");
    assert!(
        without.contains("./config/kiosk:/config"),
        "its own directory is mounted either way: {without}"
    );
}

/// On an NFS export a service taking the library mounts the project's one declared
/// volume where a path would be bound, and a service leaving it mounts nothing of it.
#[test]
fn on_an_nfs_export_the_library_is_the_one_declared_volume() {
    let export = crate::config::storage::Export {
        server: "nas.local".to_owned(),
        path: "/volume1/media".to_owned(),
    };
    let reading = Reading {
        nfs: Some(&export),
        ..Reading::bare()
    };
    let taking = written(&installed(vec![placed()]), &reading);
    assert_eq!(beneath_the_library(&taking), ["data:/data"], "{taking}");
    let leaving = written(
        &installed(vec![Placed {
            takes_data: false,
            ..placed()
        }]),
        &reading,
    );
    assert!(beneath_the_library(&leaving).is_empty(), "{leaving}");
}

/// An image that keeps its configuration elsewhere gets the same one directory,
/// mounted where it actually reads it.
///
/// The source is lemonfiber's on both readings and there is one of it on both:
/// the target is the only thing the manifest moved.
#[test]
fn a_declared_configuration_directory_moves_the_target_and_nothing_else() {
    let entry = document(Placed {
        config_path: "/app/data".to_owned(),
        ..placed()
    });
    assert!(entry.contains("./config/kiosk:/app/data"), "got: {entry}");
    assert_eq!(mounts(&entry).len(), 2, "still two mounts: {entry}");
    assert_eq!(mounts(&document(placed())).len(), 2);
}

/// The profile is the plugin's own, so what `up` starts stays describable.
#[test]
fn the_service_sits_in_a_profile_named_for_the_plugin() {
    assert_eq!(
        list(&document(placed()), "kiosk", "profiles"),
        vec![format!("{PROFILE}kiosk")]
    );
}

#[test]
fn a_scheduled_service_is_started_by_no_up_and_brought_back_by_nothing() {
    let mut scheduled = placed();
    scheduled.fields.schedule = Some(lemonfiber_plugin::Schedule {
        setting: "kiosk:scan".to_owned(),
        default: "@daily".to_owned(),
    });
    let kept = read(&document(placed()));
    let scheduled = read(&document(scheduled));
    let field = |document: &serde_norway::Value, key: &str| {
        document
            .get("services")
            .and_then(|services| services.get("kiosk"))
            .and_then(|entry| entry.get(key))
            .cloned()
            .unwrap_or_default()
    };
    assert_eq!(
        field(&scheduled, "restart"),
        serde_norway::Value::from("no")
    );
    assert_eq!(field(&scheduled, "scale"), serde_norway::Value::from(0));
    assert_eq!(
        field(&kept, "restart"),
        serde_norway::Value::from("unless-stopped")
    );
    assert_eq!(field(&kept, "scale"), serde_norway::Value::Null);
}

/// A plugin that places nothing writes a document with nothing in it, rather
/// than a document that is not one.
#[test]
fn a_plugin_that_places_nothing_writes_a_document_with_nothing_in_it() {
    assert_eq!(
        written(&installed(Vec::new()), &Reading::bare()),
        "services: {}\n"
    );
}

/// Several services are several entries under one heading.
///
/// One is what this generation of the format admits and the record is shaped for
/// what the contract describes, so the joining is written and checked before
/// there is a manifest that needs it — a caller handed one entry would be a
/// caller that has to learn to join them the day the second arrives.
#[test]
fn a_plugin_placing_two_services_writes_both_under_one_heading() {
    let second = Placed {
        service: "kiosk-sync".to_owned(),
        takes_data: false,
        reached: None,
        ..placed()
    };
    let both = written(&installed(vec![placed(), second]), &Reading::bare());
    assert_eq!(both.matches("services:").count(), 1, "got: {both}");
    assert!(both.contains("  kiosk:\n"), "got: {both}");
    assert!(both.contains("  kiosk-sync:\n"), "got: {both}");
    assert!(
        list(&both, "kiosk-sync", "volumes").contains(&"./config/kiosk-sync:/config".to_owned()),
        "each gets its own directory: {both}"
    );
    for service in ["kiosk", "kiosk-sync"] {
        assert_eq!(
            list(&both, service, "profiles"),
            vec!["plugin-kiosk".to_owned()],
            "and both sit in the plugin's one profile: {both}"
        );
    }
}

/// Services are written in the order the record keeps them, so the file reads the
/// same twice and a diff of it says what changed rather than what was reordered.
#[test]
fn services_are_written_in_the_order_the_record_keeps_them() {
    let named = |service: &str| Placed {
        service: service.to_owned(),
        ..placed()
    };
    let both = written(
        &installed(vec![named("zeta"), named("alpha")]),
        &Reading::bare(),
    );
    let at = |service: &str| both.find(&format!("  {service}:\n"));
    assert!(
        at("zeta").is_some() && at("zeta") < at("alpha"),
        "got: {both}"
    );
}

/// The keys an entry may carry, and the whole of what it can ever carry.
///
/// What a plugin may not have, read from the other end: a mount of its own, a
/// device, a kernel capability, a network of its own, a privileged container, a
/// user override, an entrypoint, a command and an environment variable are each
/// a key that is not in this set, so a generator that grew one would fail here
/// rather than on somebody's machine.
const KEYS: &[&str] = &[
    "image",
    "profiles",
    "restart",
    "scale",
    "environment",
    "env_file",
    "ports",
    "volumes",
    "tmpfs",
    "networks",
    "network_mode",
    "depends_on",
    "security_opt",
    "cap_drop",
    "cap_add",
    "devices",
    "group_add",
    "pids_limit",
    "read_only",
    "mem_limit",
    "extra_hosts",
];

/// Every key one generated entry carries, read off the document itself.
///
/// Read rather than parsed. What is asserted is what is actually written, and a
/// YAML reader would answer about the document it made of the text rather than
/// about the text — which is the half a container engine will disagree with.
fn keys(document: &str) -> BTreeSet<String> {
    document
        .lines()
        .filter(|line| line.starts_with("    ") && !line.starts_with("     "))
        .filter(|line| !line.trim_start().starts_with('-'))
        .map(|line| {
            let line = line.trim();
            line.split(':').next().unwrap_or(line).to_owned()
        })
        .collect()
}

/// Every mount one generated entry carries.
fn mounts(document: &str) -> Vec<String> {
    list(document, "kiosk", "volumes")
}

/// One list-valued key of one service, as a YAML reader reads the document back.
///
/// Parsed rather than read off the text, because what is asked here is what a
/// container engine would make of the document; which keys are *written* is asked
/// of the text itself, by [`keys`].
fn list(document: &str, service: &str, key: &str) -> Vec<String> {
    serde_norway::from_str::<serde_norway::Value>(document)
        .ok()
        .and_then(|read| {
            read.get("services")?
                .get(service)?
                .get(key)?
                .as_sequence()
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_owned))
                        .collect()
                })
        })
        .unwrap_or_default()
}

/// Every shape an entry can be written in, so a key written only for one of them
/// is not the one a single reading misses.
fn shapes() -> Vec<String> {
    vec![
        document(placed()),
        document(Placed {
            reached: Some(Reached::Loopback {
                port: 25690,
                group: None,
            }),
            ..placed()
        }),
        document(Placed {
            reached: None,
            ..placed()
        }),
        document(Placed {
            takes_data: false,
            ..placed()
        }),
        document(Placed {
            config_path: "/app/data".to_owned(),
            ..placed()
        }),
    ]
}

/// What an entry is, as a YAML reader reads it back.
fn read(document: &str) -> serde_norway::Value {
    serde_norway::from_str(document).unwrap_or_default()
}

#[test]
fn the_egress_guard_shape_adds_its_grant_and_its_device_and_nothing_else() {
    let plain = document(placed());
    let shaped = document(Placed {
        shape: Some(Shape::EgressGuard),
        asks: Vec::new(),
        ..placed()
    });
    assert_eq!(
        list(&shaped, "kiosk", "cap_add"),
        [
            "CHOWN",
            "DAC_OVERRIDE",
            "FOWNER",
            "SETGID",
            "SETUID",
            "KILL",
            "NET_ADMIN"
        ],
        "{shaped}"
    );
    assert_eq!(
        list(&shaped, "kiosk", "devices"),
        ["/dev/net/tun:/dev/net/tun"],
        "{shaped}"
    );
    assert!(
        !plain.contains("devices") && !plain.contains("NET_ADMIN"),
        "{plain}"
    );

    let mut taken = read(&shaped);
    let entry = taken
        .get_mut("services")
        .and_then(|services| services.get_mut("kiosk"))
        .and_then(serde_norway::Value::as_mapping_mut);
    let removed = entry.map(|entry| {
        let devices = entry.remove("devices");
        let granted = entry
            .get_mut("cap_add")
            .and_then(serde_norway::Value::as_sequence_mut)
            .and_then(Vec::pop);
        (devices.is_some(), granted)
    });
    assert_eq!(
        removed,
        Some((true, Some(serde_norway::Value::from("NET_ADMIN"))))
    );
    assert_eq!(taken, read(&plain), "nothing else differs: {shaped}");
}

/// Nothing outside the permitted set is ever written.
#[test]
fn a_generated_entry_carries_no_key_outside_the_permitted_set() {
    let permitted: BTreeSet<String> = KEYS.iter().map(|&key| key.to_owned()).collect();
    for entry in shapes() {
        let carried = keys(&entry);
        assert!(!carried.is_empty(), "something was read: {entry}");
        assert!(
            carried.is_subset(&permitted),
            "carries a key outside the set: {carried:?} in {entry}"
        );
    }
}

/// Every shape an entry is written in is bounded the same way: nothing gained after
/// start, every capability dropped but the six given back, and a ceiling on processes.
#[test]
fn every_entry_is_bounded_alike_whatever_it_declared() {
    for entry in shapes() {
        assert_eq!(
            list(&entry, "kiosk", "security_opt"),
            ["no-new-privileges:true"],
            "{entry}"
        );
        assert_eq!(list(&entry, "kiosk", "cap_drop"), ["ALL"], "{entry}");
        assert_eq!(
            list(&entry, "kiosk", "cap_add"),
            [
                "CHOWN",
                "DAC_OVERRIDE",
                "FOWNER",
                "SETGID",
                "SETUID",
                "KILL"
            ],
            "{entry}"
        );
        let processes = serde_norway::from_str::<serde_norway::Value>(&entry)
            .ok()
            .and_then(|read| {
                read.get("services")?
                    .get("kiosk")?
                    .get("pids_limit")?
                    .as_u64()
            });
        assert_eq!(processes, Some(1024), "{entry}");
    }
}

/// The reading above is shown finding a key that should not be there.
///
/// Without this the gate is a measurement nobody has watched succeed: a reader
/// that always answered with the permitted set would pass every assertion above
/// and would notice nothing it exists to notice. The keys planted are ones no
/// field of the model writes, each on an entry otherwise exactly as generated.
#[test]
fn the_reading_finds_a_key_the_permitted_set_does_not_carry() {
    let permitted: BTreeSet<String> = KEYS.iter().map(|&key| key.to_owned()).collect();
    for reach in [
        "    sysctls: {net.ipv4.ip_forward: 1}",
        "    pid: host",
        "    ipc: host",
        "    privileged: true",
        "    user: \"0:0\"",
        "    userns_mode: host",
        "    entrypoint: /bin/sh",
        "    command: -c 'cat /etc/shadow'",
        "    cgroup: host",
        "    volumes_from: [door]",
    ] {
        let planted = format!("{}{reach}\n", document(placed()));
        assert!(
            !keys(&planted).is_subset(&permitted),
            "a planted {reach} is found: {planted}"
        );
    }
}

/// The mounts of `document`'s one service whose target is the library or beneath it.
fn beneath_the_library(document: &str) -> Vec<String> {
    mounts(document)
        .into_iter()
        .filter(|mount| mount.ends_with(":/data") || mount.contains(":/data/"))
        .collect()
}

/// Every shape of generated entry mounts the library once at most, so moving a file
/// between a download folder and a library folder stays a rename on one filesystem.
#[test]
fn a_generated_entry_sees_one_mount_beneath_the_library() {
    for entry in shapes() {
        let found = beneath_the_library(&entry);
        assert!(found.len() <= 1, "{found:?} beneath the library in {entry}");
    }
    assert_eq!(
        beneath_the_library(&document(placed())),
        [format!("{LIBRARY}:/data")]
    );
}

/// Both tiers render to an interface, and to different ones.
///
/// Asked of the function directly as well as through a document, because the two
/// arms are the whole of the rule and an arm nothing enters is an answer nobody
/// has read.
#[test]
fn each_tier_renders_to_its_own_interface() {
    assert_eq!(Tier::Loopback.interface(HOUSEHOLD), LOOPBACK);
    assert_eq!(Tier::Household.interface(HOUSEHOLD), HOUSEHOLD);
    assert_ne!(LOOPBACK, HOUSEHOLD);
}

/// A value holds its place in the document whatever it carries.
///
/// The reader refuses every one of these, and a record read back from disk is held
/// to the same rules; this is the writer's own half, asked of records built by hand
/// so the reader is not what makes it pass. A line break stays inside the value it
/// was written in, a directory the model refuses lands at the model's own default, and
/// the entry still carries only the permitted keys.
#[test]
fn a_value_carrying_a_line_break_stays_one_value() {
    let permitted: BTreeSet<String> = KEYS.iter().map(|&key| key.to_owned()).collect();
    let entry = document(Placed {
        image: "a/b\n    privileged: true".to_owned(),
        config_path: "/config\n    - /:/host".to_owned(),
        ..placed()
    });
    assert!(keys(&entry).is_subset(&permitted), "got: {entry}");
    assert_eq!(
        mounts(&entry),
        vec![
            format!("{LIBRARY}:/data"),
            "./config/kiosk:/config".to_owned()
        ],
        "got: {entry}"
    );
    let read = serde_norway::from_str::<serde_norway::Value>(&entry).ok();
    let image = read
        .as_ref()
        .and_then(|read| read.get("services")?.get("kiosk")?.get("image")?.as_str());
    assert_eq!(
        image.map(str::to_owned),
        Some(format!("a/b\n    privileged: true@{DIGEST}"))
    );
}

/// A dollar a plugin supplied is written as the dollar Compose reads literally.
///
/// Compose substitutes `${…}` from the stack's environment file in any value, so a
/// value from a record is doubled where it is written, and a directory holding one is
/// not written at all. The two substitutions this build writes itself are left as they
/// are.
#[test]
fn a_dollar_a_plugin_supplied_is_never_a_substitution() {
    let entry = document(Placed {
        image: "a/${KEY}".to_owned(),
        config_path: "/c$x".to_owned(),
        ..placed()
    });
    assert!(entry.contains("image: a/$${KEY}@"), "got: {entry}");
    assert!(
        mounts(&entry).contains(&"./config/kiosk:/config".to_owned()),
        "got: {entry}"
    );
    assert!(
        entry.contains(HOUSEHOLD) && entry.contains(LIBRARY),
        "got: {entry}"
    );
}

mod exposing;
mod model;
mod needing;
mod publishing;
mod running;
