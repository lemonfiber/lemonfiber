use lemonfiber_manifest::container::Network;

use super::{guard, inside, standing, up};
use crate::doctor::vpn::Up;
use lemonfiber_fixtures::scratch::Scratch;

use crate::test_support::{
    a_context, a_placed, an_installed, contracted, contracted_context, env_without_password,
    first_party, stack,
};
use crate::wiring::{Chosen, Fillers};

const GUARD: &str = "network.egress-guard";

fn torrent(service: &str, via: bool) -> crate::plugin::Placed {
    let mut placed = a_placed(service, &["download.torrent"], Some(9091));
    placed.fields.network = via.then(|| Network {
        via: Some(GUARD.to_owned()),
        fenced: false,
        internal: false,
        egress_for: None,
        fronted: false,
    });
    placed
}

fn fillers(installed: &[crate::plugin::Installed]) -> Fillers {
    stack()
        .manifest()
        .map(|manifest| Fillers::of(&manifest, installed, &Chosen::default(), None))
        .unwrap_or_default()
}

fn ctx(name: &str) -> crate::app::Ctx {
    let env = env_without_password(&format!("forwarding-reaching-{name}"));
    a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            ..crate::config::Settings::default()
        })
        .holding(env)
        .build()
}

#[tokio::test]
async fn only_torrent_fillers_taking_the_guard_are_inside_it() {
    let installed = [
        an_installed("deluge", vec![torrent("deluge", true)]),
        an_installed("seedbox", vec![torrent("seedbox", false)]),
    ];
    let ctx = ctx("only");
    let found: Vec<(String, bool)> = inside(&ctx, &fillers(&installed))
        .await
        .into_iter()
        .map(|one| (one.service, one.client.is_some()))
        .collect();
    assert_eq!(
        found,
        vec![
            ("qbittorrent".to_owned(), false),
            ("deluge".to_owned(), false)
        ]
    );
}

#[tokio::test]
async fn a_torrent_adapter_is_inside_the_guard_its_upstream_takes() {
    let mut adapter = a_placed("front", &["download.torrent"], Some(8080));
    adapter.fronts = Some("back".to_owned());
    let mut upstream = a_placed("back", &[], Some(9000));
    upstream.fields.network = Some(Network {
        via: Some(GUARD.to_owned()),
        fenced: false,
        internal: false,
        egress_for: None,
        fronted: false,
    });
    let installed = [an_installed("fronted", vec![adapter, upstream])];
    let ctx = ctx("adapter");
    let found: Vec<String> = inside(&ctx, &fillers(&installed))
        .await
        .into_iter()
        .map(|one| one.service)
        .collect();
    assert_eq!(found, vec!["qbittorrent".to_owned(), "front".to_owned()]);
}

/// The guard and the client in force among the stack's services and `installed`, those of the
/// stack that provide one of `gone` left out.
fn in_force(gone: &[&str], installed: &[crate::plugin::Installed]) -> Option<(String, String)> {
    let mut manifest = stack().manifest().ok()?;
    manifest.services.retain(|service| {
        !service
            .provides
            .iter()
            .any(|named| gone.contains(&named.as_str()))
    });
    let fillers = Fillers::of(&manifest, installed, &Chosen::default(), None);
    standing(&fillers).map(|pair| (pair.gateway, pair.client))
}

#[test]
fn the_pair_compared_is_the_guard_in_force_and_the_client_inside_it() {
    let guard = || an_installed("wireguard", vec![a_placed("wireguard", &[GUARD], None)]);
    let mut adapter = torrent("front", false);
    adapter.fronts = Some("back".to_owned());
    let mut upstream = torrent("back", true);
    upstream.provides.clear();
    let fronted = an_installed("fronted", vec![adapter, upstream]);
    let named = |guard: &str, client: &str| Some((guard.to_owned(), client.to_owned()));

    assert_eq!(in_force(&[], &[]), named("gluetun", "qbittorrent"));
    assert_eq!(
        in_force(&[GUARD], &[guard()]),
        named("wireguard", "qbittorrent")
    );
    assert_eq!(
        in_force(&[GUARD, "download.torrent"], &[guard(), fronted]),
        named("wireguard", "back")
    );
    assert_eq!(in_force(&[GUARD], &[]), None);
    assert_eq!(in_force(&[GUARD, "download.torrent"], &[guard()]), None);
}

#[tokio::test]
async fn a_guard_speaking_no_contract_is_asked_not_at_all_the_stacks_own_included() {
    let ctx = ctx("own");
    assert!(guard(&ctx, &fillers(&[])).await.is_none());

    let stranger = [an_installed(
        "wireguard",
        vec![a_placed("wireguard", &[GUARD], Some(8000))],
    )];
    let elsewhere = stack()
        .manifest()
        .map(|mut manifest| {
            manifest
                .services
                .retain(|service| !service.provides.iter().any(|named| named == GUARD));
            Fillers::of(&manifest, &stranger, &Chosen::default(), None)
        })
        .unwrap_or_default();
    let filling = elsewhere
        .filling(GUARD)
        .map(|(filler, _)| filler.id.clone());
    assert_eq!(filling.as_deref(), Some("wireguard"));
    assert!(guard(&ctx, &elsewhere).await.is_none());
}

/// A first-party plugin's guard speaking `network.egress-guard`, keyed where `keyed`,
/// with the stack's own guard gone.
fn contracted_guard(name: &str, keyed: bool) -> (Scratch, crate::app::Ctx, Fillers) {
    let project = Scratch::new(name);
    let installed = contracted("vpn", "wireguard", GUARD);
    let fillers = stack()
        .manifest()
        .map(|mut manifest| {
            manifest
                .services
                .retain(|service| !service.provides.iter().any(|named| named == GUARD));
            Fillers::trusting(
                &manifest,
                &[installed],
                &Chosen::default(),
                Some(&project),
                &first_party("vpn"),
            )
        })
        .unwrap_or_default();
    let ctx = contracted_context(&project, "wireguard", keyed).build();
    (project, ctx, fillers)
}

#[tokio::test]
async fn a_guard_speaking_its_contract_is_asked_over_it_and_one_that_cannot_be_is_not() {
    let (_kept, ctx, fillers) = contracted_guard("forwarding-contracted", true);
    assert!(guard(&ctx, &fillers).await.is_some());
    let (_unkeyed, ctx, fillers) = contracted_guard("forwarding-unkeyed", false);
    assert!(guard(&ctx, &fillers).await.is_none());
}

/// Why `up` could not ask the guard among `fillers`, where it could not.
async fn unasked(ctx: &crate::app::Ctx, fillers: &Fillers) -> Option<String> {
    match up(ctx, fillers).await {
        Up::Unasked(why) => Some(why),
        Up::Up | Up::Down(_) => None,
    }
}

#[tokio::test]
async fn a_guard_that_cannot_be_asked_up_is_said_why() {
    let ctx = ctx("up-why");
    let none = stack()
        .manifest()
        .map(|mut manifest| {
            manifest
                .services
                .retain(|service| !service.provides.iter().any(|named| named == GUARD));
            Fillers::of(&manifest, &[], &Chosen::default(), None)
        })
        .unwrap_or_default();
    assert_eq!(
        unasked(&ctx, &none).await.as_deref(),
        Some("no one service fills network.egress-guard")
    );
    assert!(unasked(&ctx, &fillers(&[]))
        .await
        .is_some_and(|why| why.ends_with("speaks no contract for network.egress-guard")));

    let (_unkeyed, ctx, fillers) = contracted_guard("forwarding-up-unkeyed", false);
    assert!(unasked(&ctx, &fillers)
        .await
        .is_some_and(|why| why.contains("cannot be reached over its contract")));
    let (_kept, ctx, fillers) = contracted_guard("forwarding-up-unanswered", true);
    assert!(unasked(&ctx, &fillers)
        .await
        .is_some_and(|why| why.contains("gave no answer within its contract: ")));
}
