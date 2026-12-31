use std::collections::BTreeSet;

use super::{stale, Beside};
use crate::ports::docker::{Container, Health, Lifecycle};
use crate::topology::{Placed, Topology};

/// The project the containers are judged for.
const PROJECT: &str = "lemonfiber";

/// A container labelled with `project` and `service`.
fn container(project: &str, service: &str) -> Container {
    Container {
        id: format!("id-{project}-{service}"),
        project: project.to_owned(),
        service: service.to_owned(),
        lifecycle: Lifecycle::Running,
        health: Health::Healthy,
        published: Vec::new(),
        mounts: Vec::new(),
        exit: None,
        entry: None,
        networks: Vec::new(),
        inside: None,
        image_id: String::new(),
        one_off: false,
    }
}

/// A topology placing each of `services` on no network.
fn placing(services: &[&str]) -> Topology {
    Topology {
        guardless: Vec::new(),
        networks: std::collections::BTreeMap::new(),
        placed: services
            .iter()
            .map(|service| ((*service).to_owned(), Placed::Nowhere))
            .collect(),
    }
}

/// The identifiers `stale` picks from `containers`, beside a project placing `placed`,
/// where `declaring` declare egress and the overlay declares `theirs`.
fn picked(
    containers: &[Container],
    placed: &[&str],
    declaring: &[&str],
    theirs: &[&str],
) -> Vec<String> {
    let topology = placing(placed);
    let declaring: BTreeSet<String> = declaring.iter().map(|one| (*one).to_owned()).collect();
    let theirs: Vec<String> = theirs.iter().map(|one| (*one).to_owned()).collect();
    stale(
        containers,
        &Beside {
            project: PROJECT,
            topology: &topology,
            declaring: &declaring,
            theirs: &theirs,
        },
    )
}

#[test]
fn the_egress_of_a_placed_service_declaring_egress_that_is_no_longer_written_is_picked() {
    assert_eq!(
        picked(
            &[
                container(PROJECT, "tracker"),
                container(PROJECT, "tracker-egress")
            ],
            &["tracker"],
            &["tracker"],
            &[],
        ),
        ["id-lemonfiber-tracker-egress"]
    );
}

#[test]
fn a_container_labelled_with_another_project_is_never_picked() {
    assert_eq!(
        picked(
            &[container("theirs", "tracker-egress")],
            &["tracker"],
            &["tracker"],
            &[],
        ),
        Vec::<String>::new()
    );
}

#[test]
fn a_service_the_project_places_is_never_picked_whatever_its_name() {
    let running = [
        container(PROJECT, "request-gate"),
        container(PROJECT, "request-gate-egress"),
    ];

    assert_eq!(
        picked(
            &running,
            &["request-gate", "request-gate-egress"],
            &["request-gate"],
            &[],
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        picked(&running, &["request-gate"], &["request-gate"], &[]),
        ["id-lemonfiber-request-gate-egress"]
    );
}

#[test]
fn a_service_the_operators_overlay_declares_is_never_picked() {
    let running = [container(PROJECT, "jellyfin-egress")];

    assert_eq!(
        picked(&running, &["jellyfin"], &["jellyfin"], &["jellyfin-egress"]),
        Vec::<String>::new()
    );
    assert_eq!(
        picked(&running, &["jellyfin"], &["jellyfin"], &[]),
        ["id-lemonfiber-jellyfin-egress"]
    );
}

#[test]
fn the_namesake_of_a_service_declaring_no_egress_or_placed_nowhere_is_never_picked() {
    let running = [container(PROJECT, "prowlarr-egress")];

    assert_eq!(
        picked(&running, &["prowlarr"], &[], &[]),
        Vec::<String>::new()
    );
    assert_eq!(
        picked(&running, &[], &["prowlarr"], &[]),
        Vec::<String>::new()
    );
    assert_eq!(
        picked(&running, &["prowlarr"], &["prowlarr"], &[]),
        ["id-lemonfiber-prowlarr-egress"]
    );
}
