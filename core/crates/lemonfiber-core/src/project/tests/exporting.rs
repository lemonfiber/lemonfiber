//! Where an exporter is published: on loopback at a port the engine chooses, by the
//! service whose network it runs inside where it runs inside another's.

use super::{carried, entry, inside_the_guard, ports, project};
use crate::test_support::{a_placed, an_installed};

/// An exporter inside the guard is published by the guard, on loopback at a port the
/// engine chooses, and a stack service's exporter on its own entry.
#[test]
fn an_exporter_inside_the_guard_is_published_by_the_guard_and_a_stack_ones_by_itself() {
    let exporter = |port| lemonfiber_manifest::container::Metrics {
        port,
        path: "/metrics".to_owned(),
        series: vec!["up".to_owned()],
    };
    let mut inside = a_placed("bridge", &[], None);
    inside.reached = None;
    inside.fields.network = Some(inside_the_guard());
    inside.fields.metrics = Some(exporter(9707));
    let mut manifest = carried();
    let stack = manifest
        .services
        .iter_mut()
        .find(|service| service.id == "sonarr");
    if let Some(stack) = stack {
        stack.metrics = Some(exporter(9708));
    }
    let project = project(&manifest, &[an_installed("bridge", vec![inside])]);
    let loopback = crate::project::entry::LOOPBACK;
    assert_eq!(ports(&entry(&project, "bridge")), Vec::<String>::new());
    assert!(ports(&entry(&project, "gluetun")).contains(&format!("{loopback}::9707")));
    assert!(ports(&entry(&project, "sonarr")).contains(&format!("{loopback}::9708")));
}
