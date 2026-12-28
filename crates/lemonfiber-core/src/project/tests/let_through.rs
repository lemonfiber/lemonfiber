//! A service behind a fence the operator lets reach the core: its fence is handed the one
//! address and port the core listens on, on a network that translates off the host, and both
//! end with the grant.

use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddrV4};

use lemonfiber_manifest::container::{Network, Posture};

use super::super::{generated, Project, Reading};
use super::{carried, entry, environment};
use crate::fence::{Answered, CORE};
use crate::plugin::{Grant, Installed};
use crate::test_support::fencing::{self, HOST, IMAGE};
use crate::test_support::letting::{
    a_renderer, a_renderer_let_through, letting, RENDERER, RENDERER_ADAPTER,
};
use crate::test_support::{a_placed, an_installed};
use crate::topology::Placed;
use crate::wiring::Chosen;

/// Where the core listens, in these cases.
const AT: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(172, 17, 0, 1), 20_123);

/// `installed` written where the core listens at `core`, every network answered.
fn written(installed: &[Installed], core: Option<SocketAddrV4>) -> Project {
    fencing::settled(|networks: &BTreeMap<String, Answered>| {
        generated(
            &carried(),
            installed,
            &Chosen::read(None),
            &Reading {
                fence: Some(IMAGE),
                host: &HOST,
                networks,
                nftables: true,
                core,
                ..Reading::bare()
            },
        )
    })
}

/// What the fence of `service` is handed as the opening to the core.
fn handed(project: &Project, service: &str) -> String {
    environment(&entry(project, &crate::fence::of(service)), CORE)
}

/// Whether the network carrying the ports of the fence of `service` translates its addresses
/// off the host; nothing where it is on none.
fn translates(project: &Project, service: &str) -> Option<bool> {
    let on = project
        .topology
        .placed
        .get(&crate::fence::of(service))
        .and_then(Placed::on)?;
    on.keys()
        .filter_map(|network| project.topology.networks.get(network))
        .find(|network| !network.internal)
        .map(|network| network.masquerade)
}

#[test]
fn a_fence_is_opened_to_the_core_only_for_a_service_the_operator_lets_through() {
    let open = written(&[a_renderer_let_through()], Some(AT));
    let closed = written(&[a_renderer()], Some(AT));

    for service in [RENDERER, RENDERER_ADAPTER] {
        assert_eq!(handed(&open, service), "172.17.0.1:20123", "{service}");
        assert_eq!(translates(&open, service), Some(true), "{service}");
        assert_eq!(handed(&closed, service), "", "{service}");
    }
    assert_eq!(translates(&closed, RENDERER_ADAPTER), Some(false));
}

#[test]
fn a_fence_stays_closed_where_the_core_has_listened_nowhere() {
    let project = written(&[a_renderer_let_through()], None);

    assert_eq!(handed(&project, RENDERER), "");
    assert_eq!(handed(&project, RENDERER_ADAPTER), "");
}

#[test]
fn a_grant_opens_the_fence_of_its_own_service_and_capability_alone() {
    let one = Installed {
        granted: vec![
            letting(RENDERER, Some(1)),
            Grant::of_the_core(RENDERER_ADAPTER, "media.serve"),
        ],
        ..a_renderer()
    };
    let project = written(&[one], Some(AT));

    assert_eq!(handed(&project, RENDERER), AT.to_string());
    assert_eq!(handed(&project, RENDERER_ADAPTER), "");
}

/// **A service that publishes nothing gets a network that leaves the host while it is let
/// through, and none otherwise.**
#[test]
fn a_service_publishing_nothing_gets_a_translating_network_only_while_let_through() {
    let mut quiet = a_placed("quiet", &["metrics.render"], None);
    quiet.fields.posture = Posture::Confined;
    quiet.fields.network = Some(Network {
        internal: true,
        ..Network::default()
    });
    let mut speaker = a_placed("speaker", &[], None);
    speaker.listens = Some(8080);
    speaker.speaks = vec!["metrics.render@1".to_owned()];
    speaker.fronts = Some("quiet".to_owned());
    let plugin = an_installed("quiet", vec![quiet, speaker]);
    let let_through = Installed {
        granted: vec![letting("quiet", Some(1))],
        ..plugin.clone()
    };

    assert_eq!(translates(&written(&[plugin], Some(AT)), "quiet"), None);
    let open = written(&[let_through], Some(AT));
    assert_eq!(translates(&open, "quiet"), Some(true));
    assert_eq!(handed(&open, "quiet"), AT.to_string());
}

/// **Letting one plugin through opens nothing of another's**, and no service without a fence
/// is given anything by a grant.
#[test]
fn letting_one_plugin_through_changes_no_other_service() {
    let mut other = a_placed("other", &["media.serve"], None);
    other.listens = Some(8080);
    other.speaks = vec!["media.serve@1".to_owned()];
    other.fields.posture = Posture::Confined;
    let other = an_installed("other", vec![other]);
    let before = written(&[a_renderer(), other.clone()], Some(AT));
    let after = written(&[a_renderer_let_through(), other], Some(AT));

    assert_eq!(handed(&after, "other"), "");
    assert_eq!(translates(&after, "other"), Some(false));
    assert_eq!(entry(&before, "other"), entry(&after, "other"));
}

#[test]
fn a_grant_of_a_service_behind_no_fence_gives_it_no_route_and_no_opening() {
    let mut bare = a_placed("bare", &["metrics.render"], None);
    bare.fields.posture = Posture::Confined;
    let mut speaker = a_placed("speaker", &[], None);
    speaker.speaks = vec!["metrics.render@1".to_owned()];
    speaker.fronts = Some("bare".to_owned());
    let plugin = Installed {
        granted: vec![letting("bare", Some(1))],
        ..an_installed("bare", vec![bare, speaker])
    };
    let project = written(&[plugin], Some(AT));

    assert!(!project.text.contains(CORE), "{}", project.text);
    let on = project.topology.placed.get("bare").and_then(Placed::on);
    assert!(
        on.is_some_and(|on| on
            .keys()
            .filter_map(|network| project.topology.networks.get(network))
            .all(|network| network.internal)),
        "{on:?}"
    );
}

#[test]
fn what_a_fence_is_handed_and_which_holds_a_service_are_read_from_the_project_written() {
    let project = written(&[a_renderer_let_through()], Some(AT));
    let text = &project.text;
    let fence = crate::fence::of(RENDERER);

    assert_eq!(
        crate::project::document::fence_of(text, RENDERER),
        Some(fence.clone())
    );
    assert_eq!(
        crate::project::document::environment(text, &fence, CORE),
        Some(AT.to_string())
    );
    assert_eq!(
        crate::project::document::environment(text, RENDERER, CORE),
        None
    );
    assert_eq!(crate::project::document::fence_of(text, "caddy"), None);
    assert_eq!(crate::project::document::fence_of("", RENDERER), None);
}

/// **A service sharing the network namespace of a fenced one opens that fence once it is let
/// through**, and until then the fence stays closed.
#[test]
fn a_guest_let_through_opens_the_fence_of_the_service_it_runs_inside() {
    let mut host = a_placed("host", &["egress.guard"], Some(9000));
    host.fields.posture = Posture::Confined;
    let mut guest = a_placed("guest", &["media.serve"], None);
    guest.speaks = vec!["media.serve@1".to_owned()];
    guest.fronts = Some("host".to_owned());
    guest.fields.network = Some(Network {
        fronted: true,
        ..Network::default()
    });
    let plugin = an_installed("guarding", vec![host, guest]);
    let let_through = Installed {
        granted: vec![Grant::of_the_core("guest", "media.serve")],
        ..plugin.clone()
    };

    assert_eq!(handed(&written(&[plugin], Some(AT)), "host"), "");
    assert_eq!(
        handed(&written(&[let_through], Some(AT)), "host"),
        AT.to_string()
    );
}
