//! What a choice of media server does about signing in, over servers that do both.

use std::collections::BTreeMap;

use super::serving::server;
use super::{service, written, Chosen};
use crate::plugin::Installed;
use crate::wiring::{filled, settle, substitute, Along, SignedInApart, Substitution};

const SERVE: &str = lemonfiber_contract::capabilities::media::serve::CAPABILITY;
const SOURCE: &str = lemonfiber_contract::capabilities::identity::source::CAPABILITY;

/// The media servers `ids`, each of `signing` one a household signs in through as well.
fn servers(ids: &[&str], signing: &[&str]) -> Vec<Installed> {
    ids.iter()
        .filter_map(|id| server(id))
        .map(|mut one| {
            if signing.contains(&one.plugin.as_str()) {
                for placed in one.services.iter_mut().filter(|one| one.fronts.is_some()) {
                    placed.provides.push(SOURCE.to_owned());
                }
            }
            one
        })
        .collect()
}

/// A stack whose one service asks each of `asks`, for which the stack chose Jellyfin where
/// `settled`.
fn stack(asks: &[&str], settled: bool) -> Option<lemonfiber_manifest::Manifest> {
    let choice = if settled {
        "filled_by = \"jellyfin-adapter\"\nwhy = \"It is the stack's\"\n"
    } else {
        ""
    };
    let wirings: Vec<String> = asks
        .iter()
        .map(|asked| format!("\n[[wiring]]\nby = \"asker\"\nasks = \"{asked}\"\n{choice}"))
        .collect();
    written(&format!("{}{}", service("asker", ""), wirings.concat()))
}

/// What choosing `to` for `capability` comes to over `chosen`, where it may be chosen.
fn made(
    manifest: Option<&lemonfiber_manifest::Manifest>,
    installed: &[Installed],
    chosen: &Chosen,
    (capability, to): (&str, &str),
) -> Option<Substitution> {
    let service = format!("{to}-adapter");
    substitute(manifest?, installed, chosen, capability, &service).ok()
}

/// What fills each capability `chosen` leaves the household with.
fn fills(
    manifest: Option<&lemonfiber_manifest::Manifest>,
    installed: &[Installed],
    chosen: &Chosen,
) -> BTreeMap<String, Vec<String>> {
    manifest
        .map(|manifest| filled(&settle(manifest, installed, chosen), installed))
        .unwrap_or_default()
}

/// Signing in, gone along from `was` to `to`.
fn along(was: Option<&str>, to: &str) -> Vec<Along> {
    vec![Along {
        capability: SOURCE.to_owned(),
        was: was.map(|one| format!("{one}-adapter")),
        called: format!("{to} the stand-in"),
    }]
}

/// A household that watches through `watched` and signs in through `signed_in`.
fn apart(watched: &str, signed_in: &str) -> SignedInApart {
    SignedInApart {
        watched: format!("{watched} the stand-in"),
        signed_in: format!("{signed_in} the stand-in"),
    }
}

/// The adapter and the upstream of `id`.
fn both(id: &str) -> Vec<String> {
    vec![format!("{id}-adapter"), id.to_owned()]
}

#[test]
fn there_and_back_ends_where_it_began_with_signing_in_along_both_ways() {
    let installed = servers(&["jellyfin", "emby"], &["jellyfin", "emby"]);
    let manifest = stack(&[SERVE, SOURCE], true);
    let start = Chosen::default();

    let there = made(manifest.as_ref(), &installed, &start, (SERVE, "emby"));

    assert_eq!(
        there
            .as_ref()
            .map(|one| (one.along.clone(), one.apart.clone(), one.stops.clone())),
        Some((along(Some("jellyfin"), "emby"), None, both("jellyfin")))
    );
    let moved = start.recorded(&there.map(|one| one.setting).unwrap_or_default());
    let emby = vec!["emby-adapter".to_owned()];
    assert_eq!(
        fills(manifest.as_ref(), &installed, &moved),
        BTreeMap::from([(SERVE.to_owned(), emby.clone()), (SOURCE.to_owned(), emby)])
    );

    let back = made(manifest.as_ref(), &installed, &moved, (SERVE, "jellyfin"));

    assert_eq!(
        back.as_ref()
            .map(|one| (one.along.clone(), one.apart.clone())),
        Some((along(Some("emby"), "jellyfin"), None))
    );
    assert_eq!(
        back.as_ref()
            .map(|one| (one.stops.clone(), one.starts.clone())),
        Some((both("emby"), both("jellyfin")))
    );
    let returned = moved.recorded(&back.map(|one| one.setting).unwrap_or_default());
    assert_eq!(
        fills(manifest.as_ref(), &installed, &returned),
        fills(manifest.as_ref(), &installed, &start)
    );
}

#[test]
fn a_server_running_for_its_music_alone_runs_on_when_signing_in_moves() {
    let all = ["jellyfin", "emby", "plex"];
    let installed = servers(&all, &all);
    let manifest = stack(&[SERVE, SOURCE], true);
    let start = Chosen::default();

    let chosen = made(manifest.as_ref(), &installed, &start, (SERVE, "emby"));

    assert_eq!(
        chosen.map(|one| (one.along, one.stops)),
        Some((along(Some("jellyfin"), "emby"), both("jellyfin")))
    );
}

#[test]
fn signing_in_through_another_server_stays_there_and_both_are_named() {
    let all = ["jellyfin", "emby", "plex"];
    let installed = servers(&all, &all);
    let manifest = stack(&[SERVE, SOURCE], true);
    let chosen = Chosen::read(Some("identity.source=plex-adapter"));

    let made = made(manifest.as_ref(), &installed, &chosen, (SERVE, "emby"));

    assert_eq!(
        made.map(|one| (one.along, one.apart, one.setting)),
        Some((
            Vec::new(),
            Some(apart("emby", "plex")),
            "identity.source=plex-adapter,media.serve=emby-adapter".to_owned()
        ))
    );
}

#[test]
fn choosing_where_to_sign_in_alone_moves_nothing_else_and_names_both() {
    let installed = servers(&["jellyfin", "emby"], &["jellyfin", "emby"]);
    let manifest = stack(&[SERVE, SOURCE], true);
    let start = Chosen::default();

    let made = made(manifest.as_ref(), &installed, &start, (SOURCE, "emby"));

    assert_eq!(
        made.map(|one| (one.along, one.apart, one.setting, one.stops)),
        Some((
            Vec::new(),
            Some(apart("jellyfin", "emby")),
            "identity.source=emby-adapter".to_owned(),
            Vec::new()
        ))
    );
}

#[test]
fn signing_in_nobody_was_settled_on_goes_along() {
    let installed = servers(&["jellyfin", "emby"], &["jellyfin", "emby"]);
    let manifest = stack(&[SERVE, SOURCE], false);
    let start = Chosen::default();

    let made = made(manifest.as_ref(), &installed, &start, (SERVE, "emby"));

    assert_eq!(
        made.map(|one| (one.along, one.apart)),
        Some((along(None, "emby"), None))
    );
}

#[test]
fn a_server_nobody_signs_in_through_takes_nothing_along() {
    let installed = servers(&["jellyfin", "emby"], &["jellyfin"]);
    let manifest = stack(&[SERVE, SOURCE], true);
    let start = Chosen::default();

    let made = made(manifest.as_ref(), &installed, &start, (SERVE, "emby"));

    assert_eq!(
        made.map(|one| (one.along, one.apart, one.stops)),
        Some((Vec::new(), Some(apart("emby", "jellyfin")), Vec::new()))
    );
}

#[test]
fn signing_in_nothing_asks_for_does_not_go_along() {
    let installed = servers(&["jellyfin", "emby"], &["jellyfin", "emby"]);
    let manifest = stack(&[SERVE], true);
    let start = Chosen::default();

    let made = made(manifest.as_ref(), &installed, &start, (SERVE, "emby"));

    assert_eq!(
        made.map(|one| (one.along, one.apart, one.setting)),
        Some((Vec::new(), None, "media.serve=emby-adapter".to_owned()))
    );
}

#[test]
fn two_servers_called_the_same_are_told_apart_by_their_services() {
    let mut installed = servers(&["jellyfin", "emby"], &["jellyfin", "emby"]);
    for placed in installed.iter_mut().flat_map(|one| &mut one.services) {
        placed.name = "The server".to_owned();
    }
    let manifest = stack(&[SERVE, SOURCE], true);
    let start = Chosen::default();

    let made = made(manifest.as_ref(), &installed, &start, (SOURCE, "emby"));

    assert_eq!(
        made.and_then(|one| one.apart),
        Some(SignedInApart {
            watched: "The server (jellyfin-adapter)".to_owned(),
            signed_in: "The server (emby-adapter)".to_owned(),
        })
    );
}

#[test]
fn a_server_with_an_adapter_for_each_is_one_server() {
    let mut installed = servers(&["jellyfin", "emby"], &["jellyfin"]);
    for one in installed.iter_mut().filter(|one| one.plugin == "emby") {
        let mut second = crate::test_support::a_placed("emby-people", &[SOURCE], Some(8081));
        second.fronts = Some("emby".to_owned());
        one.services.push(second);
    }
    let manifest = stack(&[SERVE, SOURCE], true);
    let start = Chosen::read(Some("identity.source=emby-people"));

    let made = made(manifest.as_ref(), &installed, &start, (SERVE, "emby"));

    assert_eq!(
        made.map(|one| (one.along, one.apart)),
        Some((Vec::new(), None))
    );
}
