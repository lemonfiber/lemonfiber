//! A confined service that publishes a port: run inside a fence holding only what is inside
//! its own networks, since the network carrying its port routes off the host through its
//! gateway, whatever it declares.

use lemonfiber_manifest::container::inside::Internal;
use std::collections::BTreeMap;

use lemonfiber_manifest::container::egressed::{Egress, Host};
use lemonfiber_manifest::container::{Network, Posture, Publish};
use lemonfiber_manifest::Manifest;
use serde_norway::Value as Yaml;

use super::super::{generated, Project, Reading};
use super::{carried, entry, inside_the_guard, ports, sequence, text};
use crate::fence::{Answered, Rules};
use crate::plugin::{Installed, Reached};
use crate::test_support::fencing::{self, HOST, IMAGE as FENCE};
use crate::test_support::{a_placed, an_installed};
use crate::topology::Placed;
use crate::wiring::Chosen;

/// A plugin's service `id`, in `posture`, publishing its port on loopback where
/// `publishing`, and declaring itself fenced where `fenced`.
fn lookup(id: &str, posture: Posture, publishing: bool, fenced: bool) -> Installed {
    let mut lookup = a_placed(id, &[], Some(4000));
    lookup.fields.posture = posture;
    lookup.reached = publishing.then_some(Reached::Loopback {
        port: 4000,
        group: None,
    });
    lookup.fields.network = fenced.then(|| Network {
        fenced: true,
        ..Network::default()
    });
    an_installed(id, vec![lookup])
}

fn written(installed: &[Installed], networks: &BTreeMap<String, Answered>) -> Project {
    written_over(&carried(), installed, networks)
}

fn written_over(
    manifest: &Manifest,
    installed: &[Installed],
    networks: &BTreeMap<String, Answered>,
) -> Project {
    generated(
        manifest,
        installed,
        &Chosen::read(None),
        &Reading {
            fence: Some(FENCE),
            host: &HOST,
            networks,
            nftables: true,
            ..Reading::bare()
        },
    )
}

/// `installed` written with every network it declares answered.
fn settled(installed: &[Installed]) -> Project {
    fencing::settled(|networks| written(installed, networks))
}

#[test]
fn a_confined_service_publishing_a_port_runs_inside_a_fence_holding_only_what_is_inside() {
    for fenced in [false, true] {
        let project = settled(&[lookup("lookup", Posture::Confined, true, fenced)]);
        let lookup = entry(&project, "lookup");
        let fence = entry(&project, "lookup-fence");

        assert!(
            !project.unfenced.iter().any(|(id, _)| id == "lookup"),
            "{fenced}: {:?}",
            project.unfenced
        );
        assert_eq!(text(&lookup, "network_mode"), "service:lookup-fence");
        assert!(ports(&lookup).is_empty(), "{fenced}");
        assert_eq!(ports(&fence), ["127.0.0.1:4000:4000"], "{fenced}");
        assert_eq!(sequence(&fence, "command"), ["stack"], "{fenced}");
        assert_eq!(sequence(&fence, "dns_search"), ["."], "{fenced}");
        assert_eq!(
            project.topology.placed.get("lookup"),
            Some(&Placed::Inside("lookup-fence".to_owned()))
        );
    }
}

#[test]
fn only_a_confined_service_that_publishes_is_fenced_for_it() {
    for (posture, publishing, fenced, rules) in [
        (Posture::Confined, true, false, Some(Rules::Inward)),
        (Posture::Confined, true, true, Some(Rules::Inward)),
        (Posture::Confined, false, false, None),
        (Posture::Confined, false, true, Some(Rules::Outward)),
        (Posture::Standard, true, false, None),
        (Posture::Standard, true, true, Some(Rules::Outward)),
    ] {
        let project = settled(&[lookup("lookup", posture, publishing, fenced)]);
        let fence = entry(&project, "lookup-fence");
        let held = (!fence.is_null()).then(|| {
            if sequence(&fence, "command") == ["stack"] {
                Rules::Inward
            } else {
                Rules::Outward
            }
        });

        assert_eq!(
            held, rules,
            "{posture:?}, publishing {publishing}, fenced {fenced}"
        );
    }
}

/// What the engine is asked before a start is read from the very inputs the start writes
/// from: every service it says runs behind a fence is written inside one or held back for
/// want of one, every service it says declares egress is written beside one or held back,
/// and no other is.
#[test]
fn what_is_asked_before_a_start_is_what_the_start_writes_behind_a_fence_or_beside_an_egress() {
    let mut internal = a_placed("dashy", &[], Some(4100));
    internal.fields.network = Some(Network {
        internal: Internal::Declared(true),
        ..Network::default()
    });
    let mut egressed = a_placed("requests", &[], Some(5055));
    egressed.fields.egress = Some(Egress {
        hosts: vec![Host {
            host: "api.themoviedb.org".to_owned(),
            read_from: vec!["server/index.ts:186".to_owned()],
        }],
        opens: Vec::new(),
        read_at: None,
    });
    let installed = [
        lookup("lookup", Posture::Confined, true, false),
        lookup("solver", Posture::Standard, true, true),
        lookup("quiet", Posture::Confined, false, false),
        lookup("open", Posture::Standard, true, false),
        an_installed("dashy", vec![internal]),
        an_installed("requests", vec![egressed]),
    ];
    let project = settled(&installed);
    let guarded =
        crate::project::guarded(&carried(), &installed, &Chosen::read(None), false, &|_| {
            None
        });

    let mut fenced: Vec<String> = project
        .topology
        .placed
        .iter()
        .filter(|(id, placed)| **placed == Placed::Inside(crate::fence::of(id)))
        .map(|(id, _)| id.clone())
        .chain(project.unfenced.iter().map(|(id, _)| id.clone()))
        .collect();
    fenced.sort();
    fenced.dedup();
    let mut asked = guarded.fenced.clone();
    asked.sort();
    assert_eq!(asked, fenced);
    for id in ["lookup", "solver", "dashy"] {
        assert!(asked.contains(&id.to_owned()), "{id}: {asked:?}");
    }
    for id in ["quiet", "open", "requests"] {
        assert!(!asked.contains(&id.to_owned()), "{id}: {asked:?}");
    }
    assert!(guarded.egressed.contains(&"requests".to_owned()));
    for (held_back, _) in &project.unegressed {
        assert!(guarded.egressed.contains(held_back), "{held_back}");
    }
    for id in ["lookup", "solver", "dashy", "quiet", "open"] {
        assert!(!guarded.egressed.contains(&id.to_owned()), "{id}");
    }
}

/// A service running inside a confined service that publishes a port runs in the network
/// namespace of that service's fence: its ports are the fence's, the fence answers to its
/// name, and it waits for the fence and is restarted whenever the fence is, since a
/// namespace created again leaves behind everything still joined to the one it replaced.
#[test]
fn a_service_inside_a_fenced_one_is_reached_through_the_fence_and_restarted_with_it() {
    let mut manifest = carried();
    manifest.services.retain(|service| {
        !service
            .provides
            .iter()
            .any(|one| one == "network.egress-guard")
    });
    let mut tunnel = a_placed("tunnel", &["network.egress-guard"], Some(8000));
    tunnel.fields.posture = Posture::Confined;
    tunnel.reached = Some(Reached::Loopback {
        port: 8000,
        group: None,
    });
    let mut client = a_placed("client", &[], Some(18999));
    client.fields.network = Some(inside_the_guard());
    client.fields.publish = vec![Publish {
        port: 18998,
        listens: None,
    }];
    let installed = [
        an_installed("tunnel", vec![tunnel]),
        an_installed("client", vec![client]),
    ];
    let project = fencing::settled(|networks| written_over(&manifest, &installed, networks));
    let fence = entry(&project, "tunnel-fence");
    let client = entry(&project, "client");
    let waits = |entry: &Yaml, on: &str| {
        entry
            .get("depends_on")
            .and_then(|waiting| waiting.get(on))
            .and_then(|waiting| waiting.get("restart"))
            .and_then(Yaml::as_bool)
    };

    assert_eq!(text(&client, "network_mode"), "service:tunnel");
    assert_eq!(waits(&client, "tunnel"), Some(true));
    assert_eq!(waits(&client, "tunnel-fence"), Some(true));
    assert_eq!(
        waits(&entry(&project, "tunnel"), "tunnel-fence"),
        Some(true)
    );
    assert!(ports(&client).is_empty());
    assert!(ports(&entry(&project, "tunnel")).is_empty());
    let published = ports(&fence);
    assert!(
        published.iter().any(|port| port.contains("18998")),
        "{published:?}"
    );
    let named = serde_norway::to_string(&fence).unwrap_or_default();
    assert!(named.contains("client"), "{named}");
}

/// Every network a fence written for the port its service publishes joins is named for that
/// service, as it is without a fence, so a container still on it keeps it.
#[test]
fn the_networks_of_a_confined_publisher_keep_the_names_they_have_without_a_fence() {
    let project = settled(&[lookup("lookup", Posture::Confined, true, false)]);
    let on = |id: &str| {
        project
            .topology
            .placed
            .get(id)
            .and_then(Placed::on)
            .map(|on| on.keys().cloned().collect::<Vec<_>>())
            .unwrap_or_default()
    };

    assert_eq!(on("lookup-fence"), ["own__lookup"]);
    assert_eq!(
        settled(&[lookup("solver", Posture::Standard, true, true)])
            .topology
            .placed
            .get("solver-fence")
            .and_then(Placed::on)
            .map(|on| on.keys().cloned().collect::<Vec<_>>()),
        Some(vec!["own__solver-fence".to_owned()])
    );
}

/// The engine creates no container sharing another's network that names itself or a host, so
/// a fenced service's fence carries both in its place.
#[test]
fn the_name_a_fenced_service_knows_itself_by_and_the_host_it_reaches_are_written_on_its_fence() {
    let mut lookup = lookup("lookup", Posture::Confined, true, false);
    for placed in &mut lookup.services {
        placed.fields.container_hostname = Some("looking".to_owned());
        placed.speaks = vec!["media.serve@1".to_owned()];
    }
    let project = settled(&[lookup]);
    let service = entry(&project, "lookup");
    let fence = entry(&project, "lookup-fence");

    assert_eq!(text(&service, "network_mode"), "service:lookup-fence");
    assert!(service.get("hostname").is_none(), "{service:?}");
    assert!(service.get("extra_hosts").is_none(), "{service:?}");
    assert_eq!(text(&fence, "hostname"), "looking");
    assert_eq!(
        sequence(&fence, "extra_hosts"),
        [format!("{}:host-gateway", crate::notify::events::HOST)]
    );
}

/// What a plugin's install shows is its services as a start writes them: a fenced one inside
/// its fence, with the ports it publishes there, and nothing said of what the engine is only
/// asked before a start.
#[test]
fn a_preview_shows_the_fence_of_a_confined_publisher_with_its_ports() {
    let shown: Yaml =
        serde_norway::from_str(&lookup("lookup", Posture::Confined, true, false).preview())
            .unwrap_or_default();
    let written = |id: &str| {
        shown
            .get("services")
            .and_then(|services| services.get(id))
            .cloned()
            .unwrap_or_default()
    };

    assert_eq!(
        text(&written("lookup"), "network_mode"),
        "service:lookup-fence"
    );
    assert_eq!(ports(&written("lookup-fence")), ["127.0.0.1:4000:4000"]);
    assert!(written("lookup-fence").get("environment").is_none());
    assert!(written("lookup").get("environment").is_some());
}
