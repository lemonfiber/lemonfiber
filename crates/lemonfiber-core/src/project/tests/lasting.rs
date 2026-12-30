//! A VPN guard whose image reads its last rules from a file: the network it starts with, the
//! rules it is handed, and what the services inside it wait for.

use std::collections::BTreeMap;

use lemonfiber_manifest::Manifest;

use super::super::{generated, guarded, Guard, Project, Reading};
use super::{carried, entry, inside_the_guard, sequence};
use crate::fence::lasting::Lifts;
use crate::fence::Looked;
use crate::plugin::{program::pinned, Installed};
use crate::ports::docker::{Lying, Start};
use crate::test_support::fencing::IMAGE as FENCE;
use crate::test_support::{a_placed, an_installed};
use crate::wiring::Chosen;

/// Where the guard's image reads its last rules.
const RULES: &str = "/iptables/post-rules.txt";

/// The stack, its guard reading its last rules at `path`.
fn reading(path: Option<&str>) -> Manifest {
    let mut manifest = carried();
    for service in &mut manifest.services {
        if service.guards_egress() {
            service.last_rules = path.map(str::to_owned);
        }
    }
    manifest
}

/// The image the stack's guard runs.
fn image(manifest: &Manifest) -> String {
    manifest
        .services
        .iter()
        .find(|service| service.guards_egress())
        .map(lemonfiber_manifest::Service::reference)
        .unwrap_or_default()
}

/// A plugin whose one service runs inside the guard's network.
fn client() -> Installed {
    let mut client = a_placed("client", &[], None);
    client.fields.network = Some(inside_the_guard());
    an_installed("client", vec![client])
}

/// `manifest` with the client beside it, the engine shown to take `lifts` for the guard.
fn written(manifest: &Manifest, lifts: Lifts) -> Project {
    let client = client();
    let starts: BTreeMap<String, Start> = client
        .services
        .iter()
        .map(|placed| {
            let start = Start {
                entrypoint: vec!["/init".to_owned()],
                command: Vec::new(),
            };
            (pinned(placed), start)
        })
        .collect();
    let lying: BTreeMap<String, Looked> = guarded(
        manifest,
        std::slice::from_ref(&client),
        &Chosen::read(None),
        false,
        &|_| None,
    )
    .inside
    .into_iter()
    .map(|(image, paths)| (image, Looked::at(paths, Lying::default())))
    .collect();
    let lifts = BTreeMap::from([(image(manifest), lifts)]);
    generated(
        manifest,
        std::slice::from_ref(&client),
        &Chosen::read(None),
        &Reading {
            fence: Some(FENCE),
            starts: Some(&starts),
            lying: &lying,
            program: crate::fence::Program::Held,
            lifts: &lifts,
            ..Reading::bare()
        },
    )
}

/// The kernel settings the guard's entry of `project` starts its network with.
fn sysctls(project: &Project) -> Vec<String> {
    entry(project, "gluetun")
        .get("sysctls")
        .and_then(serde_norway::Value::as_mapping)
        .into_iter()
        .flatten()
        .filter_map(|(name, _)| name.as_str().map(str::to_owned))
        .collect()
}

/// The stack's guard as `project` writes it.
fn guard(project: &Project) -> Option<&Guard> {
    project
        .guards
        .iter()
        .find(|guard| guard.service == "gluetun")
}

#[test]
fn a_guards_network_is_closed_only_over_what_its_last_rules_open_again() {
    let manifest = reading(Some(RULES));
    for lifts in Lifts::every() {
        let project = written(&manifest, lifts);

        let expected: Vec<String> = lifts
            .sysctls()
            .keys()
            .map(|&name| name.to_owned())
            .collect();
        assert_eq!(sysctls(&project), expected);
        let mount = format!("./last-rules/{}:{RULES}:ro", lifts.file());
        assert!(sequence(&entry(&project, "gluetun"), "volumes").contains(&mount));
        assert_eq!(guard(&project).map(|guard| guard.lifts), Some(lifts));
    }
}

/// Whatever the engine takes, a name asked in the network of a guard handed last rules is asked
/// nowhere but inside it, and no other service's names are.
#[test]
fn a_name_asked_in_a_guards_network_is_passed_on_inside_it_alone() {
    let asked = |project: &Project, id: &str| sequence(&entry(project, id), "dns");
    for lifts in Lifts::every() {
        let project = written(&reading(Some(RULES)), lifts);
        assert_eq!(asked(&project, "gluetun"), ["127.0.0.1"]);
        assert!(asked(&project, "client").is_empty());
    }
    let unnamed = written(&reading(None), Lifts::default());
    assert!(asked(&unnamed, "gluetun").is_empty());
}

#[test]
fn a_guard_that_names_no_such_file_is_never_closed_for_good() {
    let every = Lifts {
        four: true,
        six: true,
    };
    let project = written(&reading(None), every);

    assert!(sysctls(&project).is_empty());
    assert!(!project.text.contains("last-rules"));
    let said = guard(&project)
        .and_then(|guard| guard.alone(false))
        .unwrap_or_default();
    assert!(
        said.starts_with("gluetun does not say where it reads its last rules"),
        "{said}"
    );
    assert!(said.contains("client"), "{said}");
}

#[test]
fn a_program_inside_waits_for_the_last_rule_of_a_guard_that_has_one() {
    for (path, word) in [(Some(RULES), "no-resolver"), (None, "-")] {
        let project = written(&reading(path), Lifts::default());
        let written = sequence(&entry(&project, "client"), "entrypoint");
        assert_eq!(written.get(3).map(String::as_str), Some(word));
        assert_eq!(written.last().map(String::as_str), Some("/init"));
    }
}

#[test]
fn what_is_not_closed_from_the_first_moment_is_said_and_ipv6_only_where_there_is_any() {
    let manifest = reading(Some(RULES));
    let said = |four, six, has_six| {
        guard(&written(&manifest, Lifts { four, six })).and_then(|guard| guard.alone(has_six))
    };

    assert_eq!(said(true, true, true), None);
    assert_eq!(said(true, false, false), None);
    for (four, six, has_six, over) in [
        (true, false, true, "closed over IPv6 from"),
        (false, true, true, "closed over IPv4 from"),
        (false, false, false, "closed over IPv4 from"),
        (false, false, true, "closed over IPv4 and IPv6 from"),
    ] {
        let said = said(four, six, has_six).unwrap_or_default();
        assert!(said.contains(over) && said.contains("client"), "{said}");
    }
}

#[test]
fn a_guard_with_nothing_inside_needs_nothing_said() {
    let guard = Guard {
        service: "guard".to_owned(),
        last_rules: None,
        lifts: Lifts::default(),
        networks: Vec::new(),
        inside: Vec::new(),
    };
    assert_eq!(guard.alone(true), None);
}

#[test]
fn only_a_guard_that_reads_its_last_rules_is_tried_before_a_start() {
    let client = client();
    for (path, tried) in [(Some(RULES), true), (None, false)] {
        let manifest = reading(path);
        let guarded = guarded(
            &manifest,
            std::slice::from_ref(&client),
            &Chosen::read(None),
            false,
            &|_| None,
        );
        assert_eq!(guarded.lasting == [image(&manifest)], tried);
        assert!(guarded
            .inside
            .contains_key(&client.services.first().map(pinned).unwrap_or_default()));
    }
}
