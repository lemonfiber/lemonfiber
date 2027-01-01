use std::collections::BTreeSet;

use lemonfiber_manifest::container::Posture;
use lemonfiber_manifest::container::egressed::{Egress, Host, Opens};

use super::super::{Project, Reading, UNEGRESSED, generated, topology};
use super::egressed::{EGRESS, MACHINE};
use super::{carried, entry, environment, sequence, text};
use crate::egress::{BYPASS, HOSTS, OPEN, PROXY, Unegressed};
use crate::plugin::Installed;
use crate::ports::service::RouteOut;
use crate::test_support::{a_placed, an_installed};
use crate::topology::Placed;
use crate::wiring::Chosen;

/// The service declaring an egress that reaches no host until its one `opens` is open.
const TRACKER: &str = "tracker";

/// The setting that opens it.
const SCREENSHOTS: &str = "tracker:screenshots";

/// The egress written beside it while it is open.
const ITS_EGRESS: &str = "tracker-egress";

/// The tracker, asking for a media server where `asking`, which joins it to that ask's
/// network.
fn tracker(asking: bool) -> Installed {
    let mut tracker = a_placed(TRACKER, &[], Some(6969));
    tracker.fields.posture = Posture::Standard;
    if asking {
        tracker.asks = vec![crate::plugin::Asking {
            native: None,
            capability: "media.serve".to_owned(),
            each: false,
            files: None,
            media_types: Vec::new(),
        }];
    }
    tracker.fields.egress = Some(Egress {
        hosts: Vec::new(),
        opens: vec![Opens {
            name: "Screenshot hosting".to_owned(),
            hosts: vec![Host {
                host: "api.pixhost.to".to_owned(),
                read_from: vec!["server/utils/pixhost.ts:8".to_owned()],
            }],
            settings: vec![SCREENSHOTS.to_owned()],
            plex_link: None,
        }],
        read_at: None,
    });
    an_installed(TRACKER, vec![tracker])
}

/// The operator's value for `name`, with screenshots switched on where `open`.
fn screenshots(open: bool) -> impl Fn(&str) -> Option<String> {
    move |name: &str| (open && name == SCREENSHOTS).then(|| OPEN.to_owned())
}

/// The project written with screenshots switched on where `open`.
fn written(open: bool) -> Project {
    written_asking(open, false)
}

/// The project written with screenshots switched off, the egress image the bundle pins as
/// `egress` and the engine's host answering `host`.
fn written_closed_with(egress: Option<&str>, host: &[std::net::IpAddr]) -> Project {
    let closed = screenshots(false);
    generated(
        &carried(),
        &[tracker(false)],
        &Chosen::read(None),
        &Reading {
            setting: &closed,
            egress,
            host,
            ..Reading::bare()
        },
    )
}

/// The project written with screenshots switched on where `open`, the tracker asking for
/// a media server where `asking`.
fn written_asking(open: bool, asking: bool) -> Project {
    generated(
        &carried(),
        &[tracker(asking)],
        &Chosen::read(None),
        &Reading {
            setting: &screenshots(open),
            egress: Some(EGRESS),
            host: &MACHINE,
            ..Reading::bare()
        },
    )
}

/// The networks the tracker is placed on in `project`.
fn networks_of(project: &Project) -> BTreeSet<String> {
    match project.topology.placed.get(TRACKER) {
        Some(Placed::On(on)) => on.keys().cloned().collect(),
        _ => BTreeSet::new(),
    }
}

#[test]
fn a_service_its_egress_carries_to_no_host_has_none_written_and_no_proxy() {
    let project = written(false);
    let tracker = entry(&project, TRACKER);

    assert!(entry(&project, ITS_EGRESS).is_null());
    assert_eq!(text(&tracker, "network_mode"), "none");
    assert!(sequence(&tracker, "networks").is_empty());
    assert!(project.unegressed.is_empty());
    assert_eq!(environment(&tracker, PROXY), "");
    assert_eq!(environment(&tracker, BYPASS), "");
    assert!(project.egresses_of(&[TRACKER.to_owned()]).is_empty());
    assert!(!project.topology.placed.contains_key(ITS_EGRESS));
    assert!(
        project
            .topology
            .networks
            .keys()
            .all(|network| !network.contains(ITS_EGRESS))
    );
    assert_eq!(
        project
            .routes_out
            .get(TRACKER)
            .map(|route| route.proxy.clone()),
        Some(None)
    );
    assert_eq!(
        project
            .routes_out
            .get(TRACKER)
            .map(|route| route.carried.clone()),
        Some(BTreeSet::new())
    );
}

#[test]
fn a_service_with_no_egress_gains_no_network_and_no_route_it_had_with_one() {
    let closed = written_asking(false, true);
    let open = written_asking(true, true);
    let tracker = entry(&closed, TRACKER);
    let joined: BTreeSet<String> = sequence(&tracker, "networks").into_iter().collect();
    let through_egress: BTreeSet<String> = networks_of(&open)
        .into_iter()
        .filter(|network| !network.contains(ITS_EGRESS))
        .collect();

    assert_eq!(through_egress.len(), 1);
    assert_eq!(networks_of(&open).len(), 2);
    assert_eq!(networks_of(&closed), through_egress);
    assert_eq!(joined, through_egress);
    assert_eq!(text(&tracker, "network_mode"), "");
    for network in &joined {
        assert!(!network.starts_with("own__"), "{network}");
        assert_eq!(
            closed.topology.networks.get(network),
            open.topology.networks.get(network),
            "{network}"
        );
        assert!(
            closed
                .topology
                .networks
                .get(network)
                .is_some_and(|shape| !shape.masquerade),
            "{network}"
        );
    }
}

#[test]
fn opening_a_host_writes_the_egress_and_closing_the_last_takes_it_away() {
    let closed = written(false);
    let open = written(true);
    let closed_again = written(false);
    let egress = entry(&open, ITS_EGRESS);

    assert!(entry(&closed, ITS_EGRESS).is_null());
    assert_eq!(environment(&egress, HOSTS), "api.pixhost.to");
    assert_eq!(
        environment(&entry(&open, TRACKER), PROXY),
        "http://tracker-egress:3128"
    );
    assert_eq!(
        open.egresses_of(&[TRACKER.to_owned()]),
        [ITS_EGRESS.to_owned()]
    );
    assert_eq!(
        open.routes_out.get(TRACKER),
        Some(&RouteOut {
            proxy: Some("http://tracker-egress:3128".to_owned()),
            carried: BTreeSet::from(["api.pixhost.to".to_owned()]),
            direct: open
                .routes_out
                .get(TRACKER)
                .map(|route| route.direct.clone())
                .unwrap_or_default(),
        })
    );
    assert!(entry(&closed_again, ITS_EGRESS).is_null());
    assert_eq!(closed_again.text, closed.text);
}

#[test]
fn the_networks_read_apart_from_the_project_are_the_ones_it_declares_either_way() {
    for open in [false, true] {
        let project = written(open);
        let read = topology(
            &carried(),
            &[tracker(false)],
            &Chosen::read(None),
            false,
            &screenshots(open),
        );

        assert_eq!(read.networks, project.topology.networks, "open: {open}");
        assert_eq!(read.placed, project.topology.placed, "open: {open}");
    }
}

#[test]
fn a_service_carried_to_no_host_is_still_held_back_where_no_egress_could_be_written_for_it() {
    for (project, why) in [
        (written_closed_with(None, &MACHINE), Unegressed::Unpinned),
        (
            written_closed_with(Some(EGRESS), &[]),
            Unegressed::Unaddressed,
        ),
    ] {
        let tracker = entry(&project, TRACKER);

        let held: Vec<&Unegressed> = project
            .unegressed
            .iter()
            .filter(|(service, _)| service == TRACKER)
            .map(|(_, why)| why)
            .collect();
        assert_eq!(held, [&why], "{why:?}");
        assert!(
            sequence(&tracker, "profiles").contains(&UNEGRESSED.to_owned()),
            "{why:?}"
        );
        assert!(entry(&project, ITS_EGRESS).is_null(), "{why:?}");
        assert!(!project.routes_out.contains_key(TRACKER), "{why:?}");
    }
    assert!(
        written_closed_with(Some(EGRESS), &MACHINE)
            .unegressed
            .iter()
            .all(|(service, _)| service != TRACKER)
    );
}
