//! What a part closed to the household publishes, on this machine and beyond it.

use std::collections::BTreeSet;

use super::{carried, entry, ports, Reading};
use crate::plugin::Reached;
use crate::test_support::{a_placed, an_installed};

/// The part's port, a port of it kept on this machine, and its exporter's.
const PORT: u16 = 5055;

/// The port the adapter, or a part speaking for itself, speaks its contracts on.
const SPOKEN: u16 = 8080;

/// What `part` publishes beside an adapter speaking `speaks` in front of it, where one is, while
/// it is `closed`.
fn published(tier: Reached, speaks: Option<&str>, closed: bool) -> Vec<String> {
    let mut part = a_placed("asker", &[], Some(PORT));
    part.reached = Some(tier);
    part.fields.metrics = Some(lemonfiber_manifest::container::Metrics {
        port: 9100,
        path: "/metrics".to_owned(),
        series: vec!["up".to_owned()],
    });
    let mut services = vec![part];
    if let Some(speaks) = speaks {
        let mut adapter = a_placed("asker-adapter", &[], Some(SPOKEN));
        adapter.speaks = vec![speaks.to_owned()];
        adapter.fronts = Some("asker".to_owned());
        services.push(adapter);
    }
    project(services, closed)
}

/// What `asker` among `services` publishes while it is `closed`.
fn project(services: Vec<crate::plugin::Placed>, closed: bool) -> Vec<String> {
    let unopened: BTreeSet<String> = closed.then(|| "asker".to_owned()).into_iter().collect();
    let project = super::generated(
        &carried(),
        &[an_installed("asking", services)],
        &crate::wiring::Chosen::read(None),
        &Reading {
            unopened: &unopened,
            ..Reading::bare()
        },
    );
    ports(&entry(&project, "asker"))
}

fn household() -> Reached {
    Reached::Household {
        port: PORT,
        hostname: "asks".to_owned(),
        group: None,
    }
}

/// A part that is claimed is asked by this machine alone while it is closed, and one kept on
/// this machine stays there.
#[test]
fn a_closed_part_publishes_on_this_machine_alone() {
    let own = |published: &[String]| -> Vec<String> {
        published
            .iter()
            .filter(|one| one.contains(&PORT.to_string()))
            .cloned()
            .collect()
    };
    let open = published(household(), Some("owner.claim@1"), false);
    assert_eq!(own(&open), ["0.0.0.0:5055:5055"]);
    let closed = published(household(), Some("owner.claim@1"), true);
    assert_eq!(own(&closed), ["127.0.0.1:5055:5055"]);
    let kept_here = Reached::Loopback {
        port: PORT,
        group: None,
    };
    let closed = published(kept_here, Some("owner.claim@1"), true);
    assert_eq!(own(&closed), ["127.0.0.1:5055:5055"]);
}

/// **A request service publishes nothing until its owner exists**, on this machine either and
/// its exporter's port included, whether or not it declares egress.
#[test]
fn a_request_service_waiting_for_its_owner_publishes_nothing() {
    assert!(!published(household(), Some("request.intake@1.4"), false).is_empty());
    assert_eq!(
        published(household(), Some("request.intake@1.4"), true),
        Vec::<String>::new()
    );
}

/// A request service no adapter fronts keeps the port it speaks its contract on, and no other
/// beyond this machine.
#[test]
fn a_request_service_that_speaks_for_itself_keeps_the_port_it_speaks_on() {
    let mut part = a_placed("asker", &[], Some(PORT));
    part.reached = Some(household());
    part.speaks = vec!["request.intake@1.4".to_owned()];
    part.contract = Some(SPOKEN);
    let closed = project(vec![part], true);
    assert!(
        closed.contains(&format!("127.0.0.1::{SPOKEN}")),
        "{closed:?}"
    );
    assert!(
        closed.iter().all(|one| one.starts_with("127.0.0.1:")),
        "{closed:?}"
    );
}

/// **What closes a part closes it under the id it really has**: no port of one running in the place
/// of the stack's service of that id is on the network, and the stack's own is held back while an
/// install of it is cut off.
#[test]
fn a_part_of_the_bundle_is_closed_under_the_id_the_stack_has_too() {
    for (part, publishes) in [("audiobookshelf", true), ("seerr", false)] {
        let every = crate::test_support::adapted::installed_parts();
        let installed: Vec<_> = every.into_iter().filter(|one| one.plugin == part).collect();
        let named = BTreeSet::from([part.to_owned()]);
        let written = |installed: &[crate::plugin::Installed], reading: &Reading<'_>| {
            let chosen = crate::wiring::Chosen::read(None);
            let project = super::generated(&carried(), installed, &chosen, reading);
            (ports(&entry(&project, part)), project.unfinished)
        };
        let lan = |ports: &[String]| ports.iter().any(|one| !one.starts_with("127.0.0.1:"));

        let (open, _) = written(&[], &Reading::bare());
        assert_eq!(lan(&open), publishes, "{part}: {open:?}");

        let closed = Reading {
            unopened: &named,
            ..Reading::bare()
        };
        let (closed, unfinished) = written(&installed, &closed);
        assert!(!lan(&closed), "{part}: {closed:?}");
        assert!(unfinished.is_empty());

        let cut_off = Reading {
            unfinished: &named,
            ..Reading::bare()
        };
        let (held, unfinished) = written(&[], &cut_off);
        assert!(!held.is_empty(), "{part}: it is held back as it is written");
        assert_eq!(unfinished, [part]);
        let (_, unfinished) = written(&installed, &cut_off);
        assert!(unfinished.is_empty(), "the part itself is no stack service");
    }
}
