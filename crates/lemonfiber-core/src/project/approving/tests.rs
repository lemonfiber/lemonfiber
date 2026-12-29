use lemonfiber_manifest::container::{Network, Posture};
use lemonfiber_manifest::Manifest;

use super::needed;
use crate::plugin::{Grant, Installed};
use crate::test_support::letting::{a_renderer, letting, RENDERER, RENDERER_ADAPTER};
use crate::test_support::{a_placed, an_installed};
use crate::wiring::Chosen;

fn asked(installed: &[Installed]) -> Vec<(String, Grant)> {
    let Ok(manifest) = Manifest::from_toml(lemonfiber_bundled::STACK) else {
        unreachable!("the embedded stack parses");
    };
    needed(&manifest, installed, &Chosen::read(None), &|_| None)
}

/// A plugin's service `teller`, telling the core what happened over `media.serve`, confined
/// where `confined` and on `network`.
fn teller(confined: bool, network: Option<Network>) -> Installed {
    let mut placed = a_placed("teller", &["media.serve"], None);
    placed.listens = Some(8080);
    placed.speaks = vec!["media.serve@1".to_owned()];
    if confined {
        placed.fields.posture = Posture::Confined;
    }
    placed.fields.network = network;
    an_installed("teller", vec![placed])
}

#[test]
fn a_renderer_and_the_adapter_in_front_of_it_each_need_letting_through_their_fence() {
    assert_eq!(
        asked(&[a_renderer()]),
        vec![
            (RENDERER.to_owned(), letting(RENDERER, None)),
            (RENDERER.to_owned(), letting(RENDERER_ADAPTER, None)),
        ]
    );
}

#[test]
fn whether_it_is_granted_already_is_not_what_decides_the_need() {
    assert_eq!(
        asked(&[crate::test_support::letting::a_renderer_let_through()]),
        asked(&[a_renderer()])
    );
}

#[test]
fn every_way_behind_a_fence_needs_it_and_no_other_service_does() {
    let internal = Network {
        internal: true,
        ..Network::default()
    };
    let fenced = Network {
        fenced: true,
        ..Network::default()
    };
    for (confined, network, needs) in [
        (true, None, true),
        (true, Some(internal.clone()), true),
        (false, Some(internal), true),
        (false, Some(fenced), true),
        (false, None, false),
    ] {
        let asked = asked(&[teller(confined, network.clone())]);
        let expected = if needs {
            vec![(
                "teller".to_owned(),
                Grant::of_the_core("teller", "media.serve"),
            )]
        } else {
            Vec::new()
        };
        assert_eq!(asked, expected, "confined {confined}, on {network:?}");
    }
}

#[test]
fn a_service_behind_a_fence_that_reaches_the_core_for_nothing_needs_nothing() {
    let mut quiet = a_placed("quiet", &["library.serve"], Some(8080));
    quiet.fields.network = Some(Network {
        internal: true,
        ..Network::default()
    });
    assert!(asked(&[an_installed("quiet", vec![quiet])]).is_empty());
}

#[test]
fn a_service_whose_fence_id_another_holds_still_needs_it() {
    let mut plugin = a_renderer();
    plugin
        .services
        .push(a_placed(&crate::fence::of(RENDERER), &[], None));
    assert!(asked(&[plugin]).contains(&(RENDERER.to_owned(), letting(RENDERER, None))));
}

#[test]
fn a_service_running_inside_one_behind_a_fence_needs_it_too() {
    let mut host = a_placed("host", &["egress.guard"], Some(9000));
    host.fields.posture = Posture::Confined;
    let mut guest = a_placed("guest", &["media.serve"], None);
    guest.speaks = vec!["media.serve@1".to_owned()];
    guest.fronts = Some("host".to_owned());
    guest.fields.network = Some(Network {
        fronted: true,
        ..Network::default()
    });
    let asked = asked(&[an_installed("guarding", vec![host, guest])]);
    assert!(
        asked.contains(&(
            "guarding".to_owned(),
            Grant::of_the_core("guest", "media.serve")
        )),
        "{asked:?}"
    );
}
